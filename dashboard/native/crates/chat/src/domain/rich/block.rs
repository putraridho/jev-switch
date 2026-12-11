//! Block parsing: one pass over the lines. Each top-level block starts fresh (no container
//! carries over), so parsing can resume at any block start that complete lines decide.

use std::ops::Range;

use super::{direction, inline, Align, Block, Code, ListItem, ListMarker, Table, Text};

/// The deepest list nesting kept; deeper items sit at this depth.
const MAX_DEPTH: u8 = 8;

/// One line: where its content ends (line ending excluded) and where the next line starts.
#[derive(Clone, Copy, Debug)]
struct Line {
    start: usize,
    end: usize,
    next: usize,
}

/// A list item's opening line.
#[derive(Clone, Copy, Debug)]
struct ItemStart {
    indent: usize,
    marker: ListMarker,
    /// Where the item's text starts (after the marker and a task box).
    content: usize,
    task: Option<bool>,
}

pub(super) struct Parser<'a> {
    src: &'a str,
    bytes: &'a [u8],
    blocks: Vec<Block>,
    streaming: bool,
    /// The furthest the parser has looked: past a line's ending, or past the end of the text
    /// for a line that has no ending yet (so more text could change what it says).
    seen: usize,
    scratch: inline::Scratch,
    /// A row's cell ranges, reused between rows.
    cells: Vec<Range<usize>>,
    /// The last two lines found.
    recent: [Option<Line>; 2],
}

#[inline]
fn is_blank(line: &[u8]) -> bool {
    line.iter().all(|&b| matches!(b, b' ' | b'\t' | b'\r'))
}

/// Leading spaces (a tab counts 4) and their bytes.
#[inline]
fn indent(line: &[u8]) -> (usize, usize) {
    let mut cols = 0;
    let mut bytes = 0;
    for &b in line {
        match b {
            b' ' => cols += 1,
            b'\t' => cols += 4 - cols % 4,
            _ => break,
        }
        bytes += 1;
    }
    (cols, bytes)
}

#[inline]
fn trim_end(bytes: &[u8], start: usize, mut end: usize) -> usize {
    while end > start && matches!(bytes[end - 1], b' ' | b'\t' | b'\r') {
        end -= 1;
    }
    end
}

impl<'a> Parser<'a> {
    pub(super) fn new(src: &'a str, blocks: Vec<Block>, streaming: bool) -> Self {
        Self { src, bytes: src.as_bytes(), blocks, streaming, seen: 0, scratch: inline::Scratch::default(), cells: Vec::new(), recent: [None; 2] }
    }

    pub(super) fn into_blocks(self) -> Vec<Block> {
        self.blocks
    }

    /// The line starting at `at`, noting how far the parser has looked.
    #[inline]
    fn line(&mut self, at: usize) -> Line {
        // Most lines are looked at twice (as a block's next line, then as the line itself).
        if let Some(line) = self.recent.iter().flatten().find(|line| line.start == at) {
            return *line;
        }
        let line = self.find_line(at);
        self.recent = [Some(line), self.recent[0]];
        line
    }

    fn find_line(&mut self, at: usize) -> Line {
        match self.src[at..].find('\n') {
            Some(offset) => {
                let end = at + offset;
                self.seen = self.seen.max(end + 1);
                Line { start: at, end: if end > at && self.bytes[end - 1] == b'\r' { end - 1 } else { end }, next: end + 1 }
            }
            None => {
                self.seen = usize::MAX;
                Line { start: at, end: self.src.len(), next: self.src.len() }
            }
        }
    }

    #[inline]
    fn text_of(&self, line: Line) -> &'a [u8] {
        &self.bytes[line.start..line.end]
    }

    /// Parses from `offset` to the end. Returns the last safe point found: a block start
    /// (offset, blocks before it) that complete lines decide.
    pub(super) fn run(&mut self, offset: usize) -> Option<(usize, usize)> {
        let len = self.src.len();
        let mut safe = None;
        let mut at = offset;
        loop {
            while at < len {
                let line = self.line(at);
                if !is_blank(self.text_of(line)) {
                    break;
                }
                at = line.next;
            }
            if at >= len {
                break;
            }
            if self.seen <= len {
                safe = Some((at, self.blocks.len()));
            }
            at = self.block(at);
        }
        if self.streaming {
            self.close_tail();
        }
        safe
    }

    /// While streaming, the last block's last text closes what it left open, unless a blank
    /// line has already ended it.
    fn close_tail(&mut self) {
        let tail = &self.src[self.src.trim_end().len()..];
        if tail.bytes().filter(|&b| b == b'\n').count() >= 2 {
            return;
        }
        let src = self.src;
        let scratch = &mut self.scratch;
        let mut reparse = |text: &mut Text, quoted: bool| {
            text.inlines = inline::parse(src, text.range.clone(), quoted, true, scratch);
            text.direction = direction_of(src, &text.inlines);
        };
        match self.blocks.last_mut() {
            Some(Block::Paragraph(text) | Block::Heading { text, .. }) => reparse(text, false),
            Some(Block::List(items)) => {
                if let Some(item) = items.last_mut() {
                    reparse(&mut item.text, false);
                }
            }
            Some(Block::Quote(paragraphs)) => {
                if let Some(text) = paragraphs.last_mut() {
                    reparse(text, true);
                }
            }
            Some(Block::Table(table)) => {
                if let Some(cell) = table.rows.last_mut().and_then(|row| row.iter_mut().rev().find(|cell| !cell.range.is_empty())) {
                    reparse(cell, false);
                }
            }
            Some(Block::Code(_) | Block::Rule) | None => {}
        }
    }

    fn text(&mut self, range: Range<usize>, quoted: bool) -> Text {
        let inlines = inline::parse(self.src, range.clone(), quoted, false, &mut self.scratch);
        let direction = direction_of(self.src, &inlines);
        Text { range, inlines, direction }
    }

    /// Parses the block starting at the non-blank line `at`; returns where the next starts.
    fn block(&mut self, at: usize) -> usize {
        let line = self.line(at);
        let text = self.text_of(line);
        if let Some(fence) = fence(text) {
            return self.code(line, fence);
        }
        if let Some((level, content)) = heading(text) {
            let (start, end) = (line.start + content.start, line.start + content.end);
            let text = self.text(start..end, false);
            self.blocks.push(Block::Heading { level, text });
            return line.next;
        }
        if is_rule(text) {
            self.blocks.push(Block::Rule);
            return line.next;
        }
        if quote(text).is_some() {
            return self.quote(line);
        }
        if let Some(item) = list_item(text) {
            return self.list(line, item);
        }
        if let Some(next) = self.table(line) {
            return next;
        }
        self.paragraph(line)
    }

    /// Whether `line` starts a block that ends a paragraph or list item before it.
    fn interrupts(&mut self, line: Line) -> bool {
        let text = self.text_of(line);
        fence(text).is_some()
            || heading(text).is_some()
            || is_rule(text)
            || quote(text).is_some()
            || list_item(text).is_some()
            || self.table_starts(line)
    }

    /// Whether `line` is a table's header row: it has a pipe, and the next line is a
    /// delimiter row with as many cells.
    fn table_starts(&mut self, line: Line) -> bool {
        let text = self.text_of(line);
        if !text.contains(&b'|') || line.next >= self.src.len() {
            return false;
        }
        let next = self.line(line.next);
        delimiter_columns(self.text_of(next)).is_some_and(|columns| columns == cell_count(text))
    }

    /// A paragraph's lines from `first`, until a blank line or a block that interrupts it.
    fn paragraph(&mut self, first: Line) -> usize {
        let start = first.start + indent(self.text_of(first)).1;
        let mut end = first.end;
        let mut at = first.next;
        while at < self.src.len() {
            let line = self.line(at);
            if is_blank(self.text_of(line)) || self.interrupts(line) {
                break;
            }
            end = line.end;
            at = line.next;
        }
        let end = trim_end(self.bytes, start, end);
        let text = self.text(start..end, false);
        self.blocks.push(Block::Paragraph(text));
        at
    }

    fn code(&mut self, open: Line, fence: Fence) -> usize {
        let info = self.text_of(open);
        let lang = {
            let rest = &info[fence.info..];
            let skip = rest.iter().take_while(|b| b.is_ascii_whitespace()).count();
            let word = rest[skip..].iter().take_while(|b| !b.is_ascii_whitespace() && **b != b'{').count();
            (word > 0).then(|| open.start + fence.info + skip..open.start + fence.info + skip + word)
        };
        let body_start = open.next;
        let mut at = open.next;
        let (body_end, closed) = loop {
            if at >= self.src.len() {
                break (self.src.len(), false);
            }
            let line = self.line(at);
            if closes(self.text_of(line), fence) {
                break (line.start, true);
            }
            at = line.next;
        };
        let indent = u8::try_from(fence.indent).unwrap_or(u8::MAX);
        self.blocks.push(Block::Code(Code { lang, body: body_start.min(body_end)..body_end, indent, closed }));
        if closed {
            self.line(body_end).next
        } else {
            self.src.len()
        }
    }

    fn quote(&mut self, first: Line) -> usize {
        let mut paragraphs = Vec::new();
        let mut open: Option<Range<usize>> = None;
        let mut at = first.start;
        while at < self.src.len() {
            let line = self.line(at);
            let text = self.text_of(line);
            match quote(text) {
                Some(content) => {
                    let start = line.start + content;
                    if is_blank(&text[content..]) {
                        if let Some(range) = open.take() {
                            paragraphs.push(self.text(range, true));
                        }
                    } else if let Some(range) = &mut open {
                        range.end = trim_end(self.bytes, start, line.end);
                    } else {
                        open = Some(start..trim_end(self.bytes, start, line.end));
                    }
                }
                None if open.is_some() && !is_blank(text) && !self.interrupts(line) => {
                    if let Some(range) = &mut open {
                        range.end = trim_end(self.bytes, line.start, line.end);
                    }
                }
                None => break,
            }
            at = line.next;
        }
        if let Some(range) = open {
            paragraphs.push(self.text(range, true));
        }
        self.blocks.push(Block::Quote(paragraphs));
        at
    }

    fn list(&mut self, first: Line, first_item: ItemStart) -> usize {
        let mut items = Vec::new();
        let mut indents: Vec<usize> = Vec::new();
        let mut line = first;
        let mut item = first_item;
        loop {
            // The item's depth, from its marker's indent against the open levels.
            while indents.last().is_some_and(|&top| top > item.indent) && indents.len() > 1 {
                indents.pop();
            }
            match indents.last() {
                None => indents.push(item.indent),
                Some(&top) if item.indent >= top + 2 && indents.len() < usize::from(MAX_DEPTH) + 1 => indents.push(item.indent),
                Some(_) => {}
            }
            let depth = u8::try_from(indents.len() - 1).unwrap_or(MAX_DEPTH);
            let start = line.start + item.content;
            let mut end = line.end;
            let mut at = line.next;
            let mut next_item = None;
            while at < self.src.len() {
                let next = self.line(at);
                let text = self.text_of(next);
                if is_blank(text) {
                    // A blank line: the list goes on if an item follows the blank lines.
                    let mut after = next.next;
                    while after < self.src.len() {
                        let candidate = self.line(after);
                        if !is_blank(self.text_of(candidate)) {
                            break;
                        }
                        after = candidate.next;
                    }
                    if after < self.src.len() {
                        let candidate = self.line(after);
                        let text = self.text_of(candidate);
                        if !is_rule(text) {
                            if let Some(found) = list_item(text) {
                                next_item = Some((candidate, found));
                            }
                        }
                    }
                    if next_item.is_none() {
                        at = next.start;
                    }
                    break;
                }
                if !is_rule(text) {
                    if let Some(found) = list_item(text) {
                        next_item = Some((next, found));
                        break;
                    }
                }
                if self.interrupts(next) {
                    break;
                }
                end = next.end;
                at = next.next;
            }
            let end = trim_end(self.bytes, start, end).max(start);
            let text = self.text(start..end, false);
            items.push(ListItem { depth, marker: item.marker, task: item.task, text });
            match next_item {
                Some((next_line, found)) => {
                    line = next_line;
                    item = found;
                }
                None => {
                    self.blocks.push(Block::List(items));
                    return at;
                }
            }
        }
    }

    /// A table starting at `header`, if the next line is its delimiter row.
    fn table(&mut self, header: Line) -> Option<usize> {
        if !self.table_starts(header) {
            return None;
        }
        let delimiter = self.line(header.next);
        let align = delimiter_row(self.text_of(delimiter))?;
        let columns = align.len();
        let head = self.row(header, columns);
        let mut rows = Vec::new();
        let mut at = delimiter.next;
        while at < self.src.len() {
            let line = self.line(at);
            let text = self.text_of(line);
            if is_blank(text) || !text.contains(&b'|') || fence(text).is_some() || heading(text).is_some() || quote(text).is_some() {
                break;
            }
            rows.push(self.row(line, columns));
            at = line.next;
        }
        self.blocks.push(Block::Table(Table { align, head, rows }));
        Some(at)
    }

    fn row(&mut self, line: Line, columns: usize) -> Vec<Text> {
        let mut ranges = std::mem::take(&mut self.cells);
        ranges.clear();
        cells(self.text_of(line), |cell| ranges.push(cell));
        let mut row: Vec<Text> = Vec::with_capacity(columns);
        for cell in ranges.iter().take(columns) {
            row.push(self.text(line.start + cell.start..line.start + cell.end, false));
        }
        self.cells = ranges;
        row.resize_with(columns, || Text { range: line.end..line.end, ..Text::default() });
        row
    }
}

/// The direction of a paragraph: its first strong letter outside code spans.
fn direction_of(src: &str, inlines: &[super::Inline]) -> direction::Direction {
    inlines
        .iter()
        .filter(|inline| inline.kind == super::InlineKind::Text && !inline.marks.contains(super::Marks::CODE))
        .find_map(|inline| direction::first_strong(&src[inline.range.clone()]))
        .unwrap_or_default()
}

/// An opening code fence.
#[derive(Clone, Copy, Debug)]
struct Fence {
    byte: u8,
    len: usize,
    indent: usize,
    /// Where the info string starts in the line.
    info: usize,
}

fn fence(line: &[u8]) -> Option<Fence> {
    let (cols, skip) = indent(line);
    if cols > 3 {
        return None;
    }
    let rest = &line[skip..];
    let byte = *rest.first().filter(|b| matches!(b, b'`' | b'~'))?;
    let len = rest.iter().take_while(|&&b| b == byte).count();
    if len < 3 || (byte == b'`' && rest[len..].contains(&b'`')) {
        return None;
    }
    Some(Fence { byte, len, indent: cols, info: skip + len })
}

fn closes(line: &[u8], open: Fence) -> bool {
    let (cols, skip) = indent(line);
    let rest = &line[skip..];
    let len = rest.iter().take_while(|&&b| b == open.byte).count();
    cols <= 3 && len >= open.len && is_blank(&rest[len..])
}

/// `#` to `######` and a space: the level and the content's range in the line, closing `#`s
/// taken off.
fn heading(line: &[u8]) -> Option<(u8, Range<usize>)> {
    let (cols, skip) = indent(line);
    if cols > 3 {
        return None;
    }
    let rest = &line[skip..];
    let level = rest.iter().take_while(|&&b| b == b'#').count();
    if !(1..=6).contains(&level) || rest.get(level).is_some_and(|b| !matches!(b, b' ' | b'\t')) {
        return None;
    }
    let mut start = skip + level;
    while start < line.len() && matches!(line[start], b' ' | b'\t') {
        start += 1;
    }
    let mut end = trim_end(line, start, line.len());
    let hashes = line[start..end].iter().rev().take_while(|&&b| b == b'#').count();
    if hashes > 0 && (end - hashes == start || matches!(line[end - hashes - 1], b' ' | b'\t')) {
        end = trim_end(line, start, end - hashes);
    }
    let level = u8::try_from(level).unwrap_or(6);
    Some((level, start..end))
}

fn is_rule(line: &[u8]) -> bool {
    let (cols, skip) = indent(line);
    let rest = &line[skip..];
    let Some(&byte) = rest.first().filter(|b| matches!(b, b'-' | b'*' | b'_')) else { return false };
    cols <= 3
        && rest.iter().all(|&b| b == byte || matches!(b, b' ' | b'\t' | b'\r'))
        && rest.iter().filter(|&&b| b == byte).count() >= 3
}

/// `>` (after up to three spaces) and one optional space: where the content starts.
fn quote(line: &[u8]) -> Option<usize> {
    let (cols, skip) = indent(line);
    (cols <= 3 && line.get(skip) == Some(&b'>'))
        .then(|| skip + 1 + usize::from(matches!(line.get(skip + 1), Some(b' ' | b'\t'))))
}

fn list_item(line: &[u8]) -> Option<ItemStart> {
    let (cols, skip) = indent(line);
    let rest = &line[skip..];
    let (marker, len) = match rest.first()? {
        b'-' | b'*' | b'+' => (ListMarker::Bullet, 1),
        b'0'..=b'9' => {
            let digits = rest.iter().take_while(|b| b.is_ascii_digit()).count();
            if digits > 9 || !matches!(rest.get(digits), Some(b'.' | b')')) {
                return None;
            }
            let number = rest[..digits].iter().fold(0u64, |n, &d| n * 10 + u64::from(d - b'0'));
            (ListMarker::Number(number), digits + 1)
        }
        _ => return None,
    };
    if rest.get(len).is_some_and(|b| !matches!(b, b' ' | b'\t')) {
        return None;
    }
    let mut content = skip + len;
    while content < line.len() && matches!(line[content], b' ' | b'\t') {
        content += 1;
    }
    let task = match &line[content..] {
        [b'[', mark @ (b' ' | b'x' | b'X'), b']', tail @ ..] if tail.first().is_none_or(|b| matches!(b, b' ' | b'\t')) => {
            content += 3;
            while content < line.len() && matches!(line[content], b' ' | b'\t') {
                content += 1;
            }
            Some(*mark != b' ')
        }
        _ => None,
    };
    Some(ItemStart { indent: cols, marker, content, task })
}

/// A table row's cells, as ranges in the line, to `each`: outer pipes dropped, split at pipes
/// that are not escaped, each cell trimmed. Returns how many there are.
fn cells(line: &[u8], mut each: impl FnMut(Range<usize>)) -> usize {
    let mut start = indent(line).1;
    let mut end = trim_end(line, start, line.len());
    if line.get(start) == Some(&b'|') {
        start += 1;
    }
    if end > start && line[end - 1] == b'|' && (end < 2 || line[end - 2] != b'\\') {
        end -= 1;
    }
    let mut count = 1;
    let mut cell = start;
    let mut at = start;
    while at < end {
        match line[at] {
            b'\\' => at += 2,
            b'|' => {
                each(trim(line, cell, at));
                count += 1;
                at += 1;
                cell = at;
            }
            _ => at += 1,
        }
    }
    each(trim(line, cell, end.max(cell)));
    count
}

/// How many cells a table row has.
fn cell_count(line: &[u8]) -> usize {
    cells(line, |_| {})
}

fn trim(line: &[u8], mut start: usize, end: usize) -> Range<usize> {
    let end = trim_end(line, start, end.min(line.len()));
    while start < end && matches!(line[start], b' ' | b'\t') {
        start += 1;
    }
    start..end
}

/// A delimiter row's cell's alignment (`:--`, `:-:`, `--:`, `---`), if it is one.
fn alignment(cell: &[u8]) -> Option<Align> {
    let left = cell.first() == Some(&b':');
    let right = cell.len() > 1 && cell.last() == Some(&b':');
    let dashes = &cell[usize::from(left)..cell.len() - usize::from(right)];
    (!dashes.is_empty() && dashes.iter().all(|&b| b == b'-')).then_some(match (left, right) {
        (true, true) => Align::Center,
        (true, false) => Align::Left,
        (false, true) => Align::Right,
        (false, false) => Align::None,
    })
}

/// `| :-- | :-: | --: |`: how many columns, if the line is a delimiter row.
fn delimiter_columns(line: &[u8]) -> Option<usize> {
    if !line.contains(&b'|') {
        return None;
    }
    let mut valid = true;
    let count = cells(line, |cell| valid &= alignment(&line[cell]).is_some());
    valid.then_some(count)
}

/// `| :-- | :-: | --: |`: each column's alignment.
fn delimiter_row(line: &[u8]) -> Option<Vec<Align>> {
    delimiter_columns(line)?;
    let mut align = Vec::new();
    cells(line, |cell| align.extend(alignment(&line[cell])));
    Some(align)
}
