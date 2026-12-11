//! Inline parsing: emphasis, strong, strikethrough, code spans, links and line breaks inside
//! one paragraph, after CommonMark's delimiter algorithm (simplified: no images, no reference
//! links, no HTML).

use std::ops::Range;

use super::{Inline, InlineKind, Marks};

/// Bytes that may start inline syntax; everything else is skipped a byte at a time.
const SPECIAL: [bool; 256] = {
    let mut table = [false; 256];
    let bytes = b"\\\n`*_~[]<";
    let mut i = 0;
    while i < bytes.len() {
        table[bytes[i] as usize] = true;
        i += 1;
    }
    table
};

/// One delimiter run (`*`, `_`, `~~`) waiting to be matched.
#[derive(Clone, Copy, Debug)]
struct Delim {
    /// Its item.
    item: usize,
    byte: u8,
    /// The part not yet used, as a byte range: openers use from the end, closers from the start.
    lo: usize,
    hi: usize,
    len: usize,
    can_open: bool,
    can_close: bool,
}

impl Delim {
    #[inline]
    fn remaining(&self) -> usize {
        self.hi - self.lo
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Kind {
    Text,
    Code,
    Space,
    Break,
    /// Syntax that shows nothing (a link's brackets and destination).
    Hidden,
    /// A delimiter run; what is left of it after matching shows as text.
    Delim(usize),
}

#[derive(Clone, Debug)]
struct Item {
    range: Range<usize>,
    kind: Kind,
    href: Option<Range<usize>>,
}

/// Counts of each nesting style opened minus closed, applied as a difference array.
#[derive(Clone, Copy, Default)]
struct Delta([i32; 3]);

const STYLES: [Marks; 3] = [Marks::STRONG, Marks::EMPHASIS, Marks::STRIKE];

/// Buffers one parse needs, kept between paragraphs so a reply's paragraphs reuse them.
#[derive(Default)]
pub(super) struct Scratch {
    items: Vec<Item>,
    delims: Vec<Delim>,
    pending: Vec<usize>,
    brackets: Vec<(usize, usize)>,
    deltas: Vec<Delta>,
    openers: Vec<usize>,
}

struct Scanner<'a> {
    src: &'a str,
    bytes: &'a [u8],
    start: usize,
    end: usize,
    quoted: bool,
    items: Vec<Item>,
    delims: Vec<Delim>,
    /// Delimiters not yet processed, as indexes into `delims`.
    pending: Vec<usize>,
    /// Open `[`: its item and how many pending delimiters came before it.
    brackets: Vec<(usize, usize)>,
    deltas: Vec<Delta>,
    openers: Vec<usize>,
}

/// Parses the inline content of `range` in `src`. `quoted` lines may start with a `>` marker
/// after their indent; `auto_close` closes what is left open at the end (a streaming tail).
pub(super) fn parse(src: &str, range: Range<usize>, quoted: bool, auto_close: bool, scratch: &mut Scratch) -> Vec<Inline> {
    let bytes = &src.as_bytes()[range.clone()];
    // Plain text, the common case for table cells and short paragraphs: one span.
    if !bytes.iter().any(|&b| SPECIAL[b as usize]) {
        let end = range.start + bytes.iter().rposition(|b| !matches!(b, b' ' | b'\t' | b'\r')).map_or(0, |last| last + 1);
        return if end > range.start {
            vec![Inline { range: range.start..end, kind: InlineKind::Text, marks: Marks::NONE, href: None }]
        } else {
            Vec::new()
        };
    }
    let mut scanner = Scanner {
        src,
        bytes: src.as_bytes(),
        start: range.start,
        end: range.end,
        quoted,
        items: std::mem::take(&mut scratch.items),
        delims: std::mem::take(&mut scratch.delims),
        pending: std::mem::take(&mut scratch.pending),
        brackets: std::mem::take(&mut scratch.brackets),
        deltas: std::mem::take(&mut scratch.deltas),
        openers: std::mem::take(&mut scratch.openers),
    };
    scanner.scan(auto_close);
    let out = scanner.output(auto_close);
    scanner.recycle(scratch);
    out
}

#[inline]
fn is_space(c: Option<char>) -> bool {
    c.is_none_or(char::is_whitespace)
}

#[inline]
fn is_punct(c: Option<char>) -> bool {
    c.is_some_and(|c| if c.is_ascii() { c.is_ascii_punctuation() } else { !c.is_alphanumeric() && !c.is_whitespace() })
}

impl Scanner<'_> {
    fn push(&mut self, range: Range<usize>, kind: Kind) {
        if range.is_empty() && matches!(kind, Kind::Text | Kind::Code) {
            return;
        }
        self.items.push(Item { range, kind, href: None });
    }

    /// After a line ending at `at`: the next line's indent (and quote marker) to skip.
    fn skip_prefix(&self, mut at: usize) -> usize {
        let b = self.bytes;
        while at < self.end && matches!(b[at], b' ' | b'\t') {
            at += 1;
        }
        if self.quoted && at < self.end && b[at] == b'>' {
            at += 1;
            while at < self.end && matches!(b[at], b' ' | b'\t') {
                at += 1;
            }
        }
        at
    }

    fn char_before(&self, at: usize) -> Option<char> {
        (at > self.start).then(|| self.src[self.start..at].chars().next_back()).flatten()
    }

    fn char_at(&self, at: usize) -> Option<char> {
        (at < self.end).then(|| self.src[at..self.end].chars().next()).flatten()
    }

    fn scan(&mut self, auto_close: bool) {
        let b = self.bytes;
        let end = self.end;
        let mut i = self.start;
        let mut text = i;
        while i < end {
            match b[i] {
                b'\\' if i + 1 < end && b[i + 1].is_ascii_punctuation() => {
                    self.push(text..i, Kind::Text);
                    self.push(i + 1..i + 2, Kind::Text);
                    i += 2;
                    text = i;
                }
                b'\\' if i + 1 < end && b[i + 1] == b'\n' => {
                    self.push(text..i, Kind::Text);
                    let next = self.skip_prefix(i + 2);
                    self.push(i..next, Kind::Break);
                    i = next;
                    text = i;
                }
                b'\n' => {
                    let mut trimmed = i;
                    while trimmed > text && matches!(b[trimmed - 1], b' ' | b'\t') {
                        trimmed -= 1;
                    }
                    let hard = i - trimmed >= 2 && b[trimmed..i].iter().all(|&c| c == b' ');
                    self.push(text..trimmed, Kind::Text);
                    let next = self.skip_prefix(i + 1);
                    if next < end {
                        self.push(trimmed..next, if hard { Kind::Break } else { Kind::Space });
                    }
                    i = next;
                    text = i;
                }
                b'`' => {
                    let run = b[i..end].iter().take_while(|&&c| c == b'`').count();
                    match self.closing_backticks(i + run, run) {
                        Some(close) => {
                            self.push(text..i, Kind::Text);
                            self.code(i + run..close);
                            i = close + run;
                            text = i;
                        }
                        None if auto_close && !self.has_backtick_run(i + run) => {
                            self.push(text..i, Kind::Text);
                            self.code(i + run..end);
                            i = end;
                            text = i;
                        }
                        None => i += run,
                    }
                }
                byte @ (b'*' | b'_' | b'~') => {
                    let run = b[i..end].iter().take_while(|&&c| c == byte).count();
                    if byte == b'~' && run != 2 {
                        i += run;
                        continue;
                    }
                    self.push(text..i, Kind::Text);
                    self.delim(i, run, byte);
                    i += run;
                    text = i;
                }
                b'[' => {
                    self.push(text..i, Kind::Text);
                    self.brackets.push((self.items.len(), self.pending.len()));
                    self.push(i..i + 1, Kind::Text);
                    i += 1;
                    text = i;
                }
                b']' if !self.brackets.is_empty() => match self.link_destination(i + 1, auto_close) {
                    Some((href, after)) => {
                        self.push(text..i, Kind::Text);
                        self.link(href, i..after);
                        i = after;
                        text = i;
                    }
                    None => {
                        self.brackets.pop();
                        i += 1;
                    }
                },
                b'<' => match self.autolink(i) {
                    Some(close) => {
                        self.push(text..i, Kind::Text);
                        let url = i + 1..close;
                        self.push(i..i + 1, Kind::Hidden);
                        self.push(url.clone(), Kind::Text);
                        if let Some(item) = self.items.last_mut() {
                            item.href = Some(url);
                        }
                        self.push(close..close + 1, Kind::Hidden);
                        i = close + 1;
                        text = i;
                    }
                    None => i += 1,
                },
                _ => {
                    i += 1;
                    while i < end && !SPECIAL[b[i] as usize] {
                        i += 1;
                    }
                }
            }
        }
        let mut trimmed = end;
        while trimmed > text && matches!(b[trimmed - 1], b' ' | b'\t' | b'\r') {
            trimmed -= 1;
        }
        self.push(text..trimmed, Kind::Text);
    }

    /// Where the run of exactly `run` backticks that closes a code span starts, at or after `from`.
    fn closing_backticks(&self, from: usize, run: usize) -> Option<usize> {
        let b = self.bytes;
        let mut at = from;
        while at < self.end {
            let offset = b[at..self.end].iter().position(|&c| c == b'`')?;
            let found = at + offset;
            let len = b[found..self.end].iter().take_while(|&&c| c == b'`').count();
            if len == run {
                return Some(found);
            }
            at = found + len;
        }
        None
    }

    fn has_backtick_run(&self, from: usize) -> bool {
        self.bytes[from..self.end].contains(&b'`')
    }

    /// A code span's content: one leading and trailing space stripped when both are there,
    /// split at line endings into pieces joined by spaces.
    fn code(&mut self, mut range: Range<usize>) {
        let b = self.bytes;
        if range.len() >= 2 && b[range.start] == b' ' && b[range.end - 1] == b' ' && b[range.clone()].iter().any(|&c| c != b' ') {
            range = range.start + 1..range.end - 1;
        }
        let mut piece = range.start;
        let mut at = range.start;
        while at < range.end {
            if b[at] == b'\n' {
                self.push(piece..at, Kind::Code);
                let next = self.skip_prefix(at + 1).min(range.end);
                self.push(at..next, Kind::Space);
                at = next;
                piece = at;
            } else {
                at += 1;
            }
        }
        self.push(piece..range.end, Kind::Code);
    }

    fn delim(&mut self, at: usize, run: usize, byte: u8) {
        let before = self.char_before(at);
        let after = self.char_at(at + run);
        let left = !is_space(after) && (!is_punct(after) || is_space(before) || is_punct(before));
        let right = !is_space(before) && (!is_punct(before) || is_space(after) || is_punct(after));
        let (can_open, can_close) = if byte == b'_' {
            (left && (!right || is_punct(before)), right && (!left || is_punct(after)))
        } else {
            (left, right)
        };
        let item = self.items.len();
        self.items.push(Item { range: at..at + run, kind: Kind::Delim(self.delims.len()), href: None });
        self.pending.push(self.delims.len());
        self.delims.push(Delim { item, byte, lo: at, hi: at + run, len: run, can_open, can_close });
    }

    /// After a `]` at `at - 1`: a `(destination)` and where it ends. While streaming, a
    /// destination cut off by the end of the text counts.
    fn link_destination(&self, at: usize, auto_close: bool) -> Option<(Range<usize>, usize)> {
        let b = self.bytes;
        if at >= self.end || b[at] != b'(' {
            return None;
        }
        let mut i = at + 1;
        while i < self.end && b[i] == b' ' {
            i += 1;
        }
        let start = i;
        let mut depth = 0usize;
        while i < self.end {
            match b[i] {
                b'(' => depth += 1,
                b')' if depth == 0 => break,
                b')' => depth -= 1,
                b' ' | b'\t' | b'\n' => break,
                b'\\' if i + 1 < self.end => i += 1,
                _ => {}
            }
            i += 1;
        }
        let href = start..i.min(self.end);
        // An optional title: ` "…"` up to the closing parenthesis.
        while i < self.end && b[i] != b')' && b[i] != b'\n' {
            i += 1;
        }
        if i < self.end && b[i] == b')' {
            Some((href, i + 1))
        } else if auto_close && i >= self.end {
            Some((href, self.end))
        } else {
            None
        }
    }

    /// `<https://…>`: where the closing `>` is.
    fn autolink(&self, at: usize) -> Option<usize> {
        let rest = &self.bytes[at + 1..self.end];
        if !(rest.starts_with(b"http://") || rest.starts_with(b"https://") || rest.starts_with(b"mailto:")) {
            return None;
        }
        let len = rest.iter().position(|&c| c == b'>' || c == b' ' || c == b'<' || c == b'\n')?;
        (rest[len] == b'>').then_some(at + 1 + len)
    }

    /// Closes the innermost `[` as a link whose syntax after the text is `syntax`.
    fn link(&mut self, href: Range<usize>, syntax: Range<usize>) {
        let Some((open, pending)) = self.brackets.pop() else { return };
        let inner: Vec<usize> = self.pending.split_off(pending);
        self.ensure_deltas();
        self.process(&inner, false);
        self.items[open].kind = Kind::Hidden;
        for item in &mut self.items[open + 1..] {
            item.href = Some(href.clone());
        }
        self.items.push(Item { range: syntax, kind: Kind::Hidden, href: None });
        // No links inside links: earlier brackets are now plain text.
        self.brackets.clear();
    }

    fn ensure_deltas(&mut self) {
        self.deltas.resize(self.items.len() + 2, Delta::default());
    }

    fn style(delim: &Delim, used: usize) -> usize {
        match (delim.byte, used) {
            (b'~', _) => 2,
            (_, 2) => 0,
            _ => 1,
        }
    }

    /// CommonMark's "process emphasis" over the delimiters `order` (indexes into `delims`).
    fn process(&mut self, order: &[usize], auto_close: bool) {
        let mut openers = std::mem::take(&mut self.openers);
        openers.clear();
        // The lowest opener worth searching, per byte, closer-can-open and length mod 3.
        let mut bottom = [[[0usize; 3]; 2]; 3];
        let slot = |byte: u8| match byte {
            b'*' => 0,
            b'_' => 1,
            _ => 2,
        };
        for &closer in order {
            let c = self.delims[closer];
            if c.can_close {
                let (s, co, m) = (slot(c.byte), usize::from(c.can_open), c.len % 3);
                let mut found_any = false;
                while self.delims[closer].remaining() > 0 {
                    let c = self.delims[closer];
                    let found = (bottom[s][co][m]..openers.len()).rev().find(|&k| {
                        let o = &self.delims[openers[k]];
                        o.byte == c.byte
                            && o.remaining() > 0
                            && !((o.can_close || c.can_open) && (o.len + c.len).is_multiple_of(3) && !(o.len.is_multiple_of(3) && c.len.is_multiple_of(3)))
                            && (c.byte != b'~' || (o.remaining() >= 2 && c.remaining() >= 2))
                    });
                    let Some(k) = found else { break };
                    found_any = true;
                    let opener = openers[k];
                    let o = self.delims[opener];
                    let used = if c.byte == b'~' || (o.remaining() >= 2 && c.remaining() >= 2) { 2 } else { 1 };
                    let style = Self::style(&c, used);
                    self.deltas[o.item + 1].0[style] += 1;
                    self.deltas[c.item].0[style] -= 1;
                    self.delims[opener].hi -= used;
                    self.delims[closer].lo += used;
                    openers.truncate(k + 1);
                    if self.delims[opener].remaining() == 0 {
                        openers.pop();
                    }
                    for row in bottom.iter_mut().flatten().flatten() {
                        *row = (*row).min(openers.len());
                    }
                }
                if !found_any && self.delims[closer].remaining() > 0 {
                    bottom[s][co][m] = openers.len();
                }
            }
            let c = self.delims[closer];
            if c.can_open && c.remaining() > 0 {
                openers.push(closer);
            }
        }
        if auto_close {
            let last = self.items.len();
            while let Some(opener) = openers.pop() {
                let o = self.delims[opener];
                let used = if o.byte == b'~' || o.remaining() >= 2 { 2 } else { 1 };
                if o.byte == b'~' && o.remaining() < 2 {
                    continue;
                }
                let style = Self::style(&o, used);
                self.deltas[o.item + 1].0[style] += 1;
                self.deltas[last].0[style] -= 1;
                self.delims[opener].hi -= used;
                if self.delims[opener].remaining() > 0 {
                    openers.push(opener);
                }
            }
        }
        self.openers = openers;
    }

    /// Hands the buffers back, emptied.
    fn recycle(mut self, scratch: &mut Scratch) {
        self.items.clear();
        self.delims.clear();
        self.pending.clear();
        self.brackets.clear();
        self.deltas.clear();
        self.openers.clear();
        scratch.items = self.items;
        scratch.delims = self.delims;
        scratch.pending = self.pending;
        scratch.brackets = self.brackets;
        scratch.deltas = self.deltas;
        scratch.openers = self.openers;
    }

    fn output(&mut self, auto_close: bool) -> Vec<Inline> {
        if auto_close {
            // An open `[` while streaming: show its text without the bracket.
            for &(open, _) in &self.brackets {
                self.items[open].kind = Kind::Hidden;
            }
        }
        let pending = std::mem::take(&mut self.pending);
        self.ensure_deltas();
        self.process(&pending, auto_close);
        self.pending = pending;
        let mut out: Vec<Inline> = Vec::with_capacity(self.items.len());
        let mut depth = [0i32; 3];
        for (index, item) in self.items.iter().enumerate() {
            for (level, delta) in depth.iter_mut().zip(self.deltas[index].0) {
                *level += delta;
            }
            let mut marks = STYLES
                .iter()
                .zip(depth)
                .filter(|(_, level)| *level > 0)
                .fold(Marks::NONE, |marks, (style, _)| marks.with(*style));
            if item.href.is_some() {
                marks = marks.with(Marks::LINK);
            }
            let (range, kind) = match item.kind {
                Kind::Hidden => continue,
                Kind::Text => (item.range.clone(), InlineKind::Text),
                Kind::Code => {
                    marks = marks.with(Marks::CODE);
                    (item.range.clone(), InlineKind::Text)
                }
                Kind::Space => (item.range.clone(), InlineKind::Space),
                Kind::Break => (item.range.clone(), InlineKind::Break),
                Kind::Delim(delim) => {
                    let d = self.delims[delim];
                    (d.lo..d.hi, InlineKind::Text)
                }
            };
            if range.is_empty() && kind == InlineKind::Text {
                continue;
            }
            match out.last_mut() {
                Some(last)
                    if kind == InlineKind::Text
                        && last.kind == InlineKind::Text
                        && last.range.end == range.start
                        && last.marks == marks
                        && last.href == item.href =>
                {
                    last.range.end = range.end;
                }
                _ => out.push(Inline { range, kind, marks, href: item.href.clone() }),
            }
        }
        out
    }
}
