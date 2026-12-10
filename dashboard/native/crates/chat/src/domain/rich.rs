//! Rich replies: a reply's blocks (paragraphs, headings, lists, block quotes, fenced code,
//! tables) parsed from its Markdown text, and each paragraph's direction (right-to-left
//! detection).
//!
//! The parser is a Markdown subset written for streaming:
//!
//! - **Zero-copy.** Every block and inline span is a byte range into the reply's source text;
//!   nothing is copied until a view asks for display text.
//! - **Incremental.** [`Document::push_str`] appends what has arrived and re-parses only the
//!   tail after the last *safe point*: the start of a block that every complete line before
//!   it already decides. Text that arrives later can never change the blocks before it.
//! - **Half-finished input.** While a reply streams, the last paragraph closes what it has
//!   opened (`**bold` shows bold, `` `code `` shows code), and an unclosed fence is still a
//!   code block. [`Document::finish`] parses the tail once more as final text.
//! - **No regex, no allocation per character.** One pass over the lines, one over each
//!   paragraph's bytes, with a byte table to skip plain text.

mod block;
mod direction;
mod inline;
mod links;
#[cfg(test)]
mod tests;

use std::ops::Range;

pub use direction::{direction_of, first_strong, Direction};
pub use links::{address_ranges, linked, web_href, Link};

/// The inline styles of a span of text, as a set.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub struct Marks(u8);

impl Marks {
    /// Plain text.
    pub const NONE: Self = Self(0);
    /// `**strong**` or `__strong__`.
    pub const STRONG: Self = Self(1);
    /// `*emphasis*` or `_emphasis_`.
    pub const EMPHASIS: Self = Self(1 << 1);
    /// `~~struck~~`.
    pub const STRIKE: Self = Self(1 << 2);
    /// `` `code` ``.
    pub const CODE: Self = Self(1 << 3);
    /// `[a link](https://…)`.
    pub const LINK: Self = Self(1 << 4);

    /// Whether every style of `other` is in `self`.
    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// `self` with the styles of `other` added.
    #[inline]
    #[must_use]
    pub const fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// What an inline span stands for.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum InlineKind {
    /// Text shown as it is in the source.
    Text,
    /// A soft line break inside a paragraph, shown as one space.
    Space,
    /// A hard line break (two spaces or `\` before the line's end), shown as a new line.
    Break,
}

/// One styled span of a paragraph.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct Inline {
    /// Where it is in the source. For a [`InlineKind::Space`] or [`InlineKind::Break`], the line
    /// ending and the next line's indent or quote marker it replaces.
    pub range: Range<usize>,
    /// Text, space or line break.
    pub kind: InlineKind,
    /// Its styles.
    pub marks: Marks,
    /// For a link, where its destination is in the source.
    pub href: Option<Range<usize>>,
}

impl Inline {
    /// What it shows.
    #[inline]
    pub fn text<'a>(&self, source: &'a str) -> &'a str {
        match self.kind {
            InlineKind::Text => &source[self.range.clone()],
            InlineKind::Space => " ",
            InlineKind::Break => "\n",
        }
    }
}

/// A run of the display text with one style, the shape a text view draws.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct Run {
    /// Its length in bytes of the display text.
    pub len: usize,
    /// Its styles.
    pub marks: Marks,
    /// For a link, where its destination is in the source.
    pub href: Option<Range<usize>>,
}

/// A paragraph's text: its styled spans and its direction.
#[derive(Clone, Debug, Default, Eq, PartialEq, Hash)]
pub struct Text {
    /// Where it is in the source, markers of its block excluded.
    pub range: Range<usize>,
    /// Its spans, in order.
    pub inlines: Vec<Inline>,
    /// Which way it runs: that of its first strong letter outside code.
    pub direction: Direction,
}

impl Text {
    /// Whether it shows nothing.
    pub fn is_empty(&self) -> bool {
        self.inlines.is_empty()
    }

    /// What it shows, without styles.
    pub fn plain(&self, source: &str) -> String {
        let mut out = String::with_capacity(self.range.len());
        self.inlines.iter().for_each(|inline| out.push_str(inline.text(source)));
        out
    }

    /// What it shows and its runs of one style, adjacent spans of equal style merged.
    pub fn styled(&self, source: &str) -> (String, Vec<Run>) {
        let mut text = String::with_capacity(self.range.len());
        let mut runs: Vec<Run> = Vec::with_capacity(self.inlines.len());
        for inline in &self.inlines {
            let piece = inline.text(source);
            text.push_str(piece);
            match runs.last_mut() {
                Some(last) if last.marks == inline.marks && last.href == inline.href => last.len += piece.len(),
                _ => runs.push(Run { len: piece.len(), marks: inline.marks, href: inline.href.clone() }),
            }
        }
        (text, runs)
    }
}

/// A table column's alignment, from its delimiter row.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub enum Align {
    /// `---`: none given (drawn at the start).
    #[default]
    None,
    /// `:--`.
    Left,
    /// `:-:`.
    Center,
    /// `--:`.
    Right,
}

/// A list item's marker.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum ListMarker {
    /// `-`, `*` or `+`.
    Bullet,
    /// `1.` or `1)`, with its number.
    Number(u64),
}

/// One item of a list.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct ListItem {
    /// How deep it is nested, 0 at the top.
    pub depth: u8,
    /// Its marker.
    pub marker: ListMarker,
    /// For a task (`- [ ]`, `- [x]`), whether it is done.
    pub task: Option<bool>,
    /// Its text.
    pub text: Text,
}

/// A fenced code block.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct Code {
    /// Where its language (the info string's first word) is in the source.
    pub lang: Option<Range<usize>>,
    /// Where its lines are in the source, from the first line after the opening fence to the
    /// closing fence (or the end, while it streams).
    pub body: Range<usize>,
    /// The spaces before the opening fence, taken off each line.
    pub indent: u8,
    /// Whether the closing fence has arrived.
    pub closed: bool,
}

impl Code {
    /// Its language, if the fence names one.
    pub fn lang<'a>(&self, source: &'a str) -> Option<&'a str> {
        self.lang.clone().map(|range| &source[range])
    }

    /// Its lines, the fence's indent taken off.
    pub fn lines<'a>(&self, source: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        let indent = usize::from(self.indent);
        source[self.body.clone()].lines().map(move |line| {
            let spaces = line.bytes().take(indent).take_while(|&b| b == b' ').count();
            &line[spaces..]
        })
    }

    /// Its text as the copy button copies it: the lines joined by new lines.
    pub fn text(&self, source: &str) -> String {
        let mut out = String::with_capacity(self.body.len());
        for (index, line) in self.lines(source).enumerate() {
            if index > 0 {
                out.push('\n');
            }
            out.push_str(line);
        }
        out
    }
}

/// A table: a header row, its columns' alignments and its body rows.
#[derive(Clone, Debug, Default, Eq, PartialEq, Hash)]
pub struct Table {
    /// Each column's alignment.
    pub align: Vec<Align>,
    /// The header row, one cell per column.
    pub head: Vec<Text>,
    /// The body rows, each with one cell per column (short rows padded with empty cells).
    pub rows: Vec<Vec<Text>>,
}

impl Table {
    /// How many columns it has.
    pub fn columns(&self) -> usize {
        self.align.len()
    }
}

/// One block of a reply.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub enum Block {
    /// A paragraph.
    Paragraph(Text),
    /// `#` to `######`.
    Heading {
        /// 1 to 6.
        level: u8,
        /// Its text.
        text: Text,
    },
    /// A list's items, nested by depth.
    List(Vec<ListItem>),
    /// A block quote's paragraphs.
    Quote(Vec<Text>),
    /// A fenced code block.
    Code(Code),
    /// A table.
    Table(Table),
    /// `---`, `***` or `___`.
    Rule,
}

/// A reply's text and its blocks, kept up to date as the text streams in.
#[derive(Clone, Debug, Default)]
pub struct Document {
    source: String,
    blocks: Vec<Block>,
    /// Where re-parsing may start: a byte offset at the start of a block, and how many blocks
    /// come before it.
    safe: (usize, usize),
    finished: bool,
}

impl Document {
    /// An empty reply that is still streaming.
    pub fn new() -> Self {
        Self::default()
    }

    /// The finished reply `text`, parsed.
    pub fn parse(text: &str) -> Self {
        let mut doc = Self { source: text.to_owned(), finished: true, ..Self::default() };
        doc.reparse();
        doc
    }

    /// The reply's text so far.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Its blocks; their ranges point into [`Document::source`].
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// Whether the reply has finished streaming.
    pub fn is_finished(&self) -> bool {
        self.finished
    }

    /// Appends `chunk`, which has just arrived, and re-parses the tail. Returns the index of
    /// the first block that changed (the blocks before it are untouched).
    pub fn push_str(&mut self, chunk: &str) -> usize {
        if chunk.is_empty() {
            return self.blocks.len();
        }
        self.finished = false;
        self.source.push_str(chunk);
        self.reparse()
    }

    /// Sets the reply's whole text: an extension of the current text re-parses only the tail,
    /// anything else parses from the start. Returns the index of the first changed block.
    pub fn set(&mut self, text: &str) -> usize {
        match text.strip_prefix(self.source.as_str()) {
            Some(rest) => self.push_str(rest),
            None => {
                self.source.clear();
                self.source.push_str(text);
                self.safe = (0, 0);
                self.finished = false;
                self.reparse()
            }
        }
    }

    /// Marks the reply finished: the last block is parsed once more as final text (what it
    /// left open stays literal). Returns the index of the first changed block.
    pub fn finish(&mut self) -> usize {
        if self.finished {
            return self.blocks.len();
        }
        self.finished = true;
        self.reparse()
    }

    fn reparse(&mut self) -> usize {
        let (offset, kept) = self.safe;
        let old_tail = self.blocks.split_off(kept);
        let mut parser = block::Parser::new(&self.source, std::mem::take(&mut self.blocks), !self.finished);
        let safe = parser.run(offset).unwrap_or(self.safe);
        self.blocks = parser.into_blocks();
        self.safe = safe;
        kept + old_tail.iter().zip(&self.blocks[kept..]).take_while(|(old, new)| old == new).count()
    }
}
