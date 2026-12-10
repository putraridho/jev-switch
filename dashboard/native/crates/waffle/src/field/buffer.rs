//! A one-line text buffer: the text, the selection and the text an input method is composing,
//! with every edit a field makes. Offsets are UTF-8 byte offsets on grapheme boundaries; the
//! platform's UTF-16 offsets are turned into them here.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

/// The text of a one-line field and where its caret is.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Buffer {
    text: String,
    selected: Range<usize>,
    reversed: bool,
    marked: Option<Range<usize>>,
}

impl Buffer {
    /// The text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The selection (empty: the caret).
    pub fn selected(&self) -> Range<usize> {
        self.selected.clone()
    }

    /// The selection runs from its end back to its start.
    pub fn reversed(&self) -> bool {
        self.reversed
    }

    /// The text an input method is composing.
    pub fn marked(&self) -> Option<Range<usize>> {
        self.marked.clone()
    }

    /// Where the caret is: the moving end of the selection.
    pub fn caret(&self) -> usize {
        if self.reversed {
            self.selected.start
        } else {
            self.selected.end
        }
    }

    /// Replaces everything with `text`, the caret at its end.
    pub fn set(&mut self, text: &str) {
        let text: String = text.lines().collect::<Vec<_>>().join(" ");
        let end = text.len();
        *self = Self { text, selected: end..end, reversed: false, marked: None };
    }

    /// Moves the caret to `offset`, dropping the selection.
    pub fn move_to(&mut self, offset: usize) {
        let offset = offset.min(self.text.len());
        self.selected = offset..offset;
        self.reversed = false;
    }

    /// Moves the caret to `offset`, keeping the other end of the selection.
    pub fn select_to(&mut self, offset: usize) {
        let offset = offset.min(self.text.len());
        if self.reversed {
            self.selected.start = offset;
        } else {
            self.selected.end = offset;
        }
        if self.selected.end < self.selected.start {
            self.reversed = !self.reversed;
            self.selected = self.selected.end..self.selected.start;
        }
    }

    /// Selects everything.
    pub fn select_all(&mut self) {
        self.selected = 0..self.text.len();
        self.reversed = false;
    }

    /// The grapheme boundary before `offset`.
    pub fn previous(&self, offset: usize) -> usize {
        self.text.grapheme_indices(true).rev().find_map(|(i, _)| (i < offset).then_some(i)).unwrap_or(0)
    }

    /// The grapheme boundary after `offset`.
    pub fn next(&self, offset: usize) -> usize {
        self.text.grapheme_indices(true).find_map(|(i, _)| (i > offset).then_some(i)).unwrap_or(self.text.len())
    }

    /// Left: to the selection's start, else one grapheme back.
    pub fn left(&mut self) {
        let to = if self.selected.is_empty() { self.previous(self.caret()) } else { self.selected.start };
        self.move_to(to);
    }

    /// Right: to the selection's end, else one grapheme on.
    pub fn right(&mut self) {
        let to = if self.selected.is_empty() { self.next(self.caret()) } else { self.selected.end };
        self.move_to(to);
    }

    /// Backspace: the selection, else the grapheme before the caret. False when nothing went.
    pub fn backspace(&mut self) -> bool {
        if self.selected.is_empty() {
            let before = self.previous(self.caret());
            if before == self.caret() {
                return false;
            }
            self.select_to(before);
        }
        self.replace(None, "");
        true
    }

    /// Delete: the selection, else the grapheme after the caret. False when nothing went.
    pub fn delete(&mut self) -> bool {
        if self.selected.is_empty() {
            let after = self.next(self.caret());
            if after == self.caret() {
                return false;
            }
            self.select_to(after);
        }
        self.replace(None, "");
        true
    }

    /// The selected text.
    pub fn selection_text(&self) -> &str {
        &self.text[self.selected.clone()]
    }

    /// Puts `new` in place of `range` (else what is being composed, else the selection), the
    /// caret after it. A line break becomes a space: the field has one line.
    pub fn replace(&mut self, range: Option<Range<usize>>, new: &str) {
        let range = self.target(range);
        let new = new.replace(['\n', '\r'], " ");
        self.text.replace_range(range.clone(), &new);
        let end = range.start + new.len();
        self.selected = end..end;
        self.reversed = false;
        self.marked = None;
    }

    /// Puts `new` in place as composing text, selecting `selected` inside it (UTF-16 offsets
    /// relative to `new`).
    pub fn replace_and_mark(&mut self, range: Option<Range<usize>>, new: &str, selected: Option<Range<usize>>) {
        let range = self.target(range);
        self.text.replace_range(range.clone(), new);
        self.marked = (!new.is_empty()).then(|| range.start..range.start + new.len());
        let start16 = self.to_utf16(range.start);
        let len16 = new.encode_utf16().count();
        self.selected = match selected {
            Some(s) => self.from_utf16(&(start16 + s.start.min(len16)..start16 + s.end.min(len16))),
            None => range.start + new.len()..range.start + new.len(),
        };
        self.reversed = false;
    }

    /// Ends composing, keeping the text.
    pub fn unmark(&mut self) {
        self.marked = None;
    }

    /// Selects a UTF-16 range.
    pub fn select_utf16(&mut self, range: &Range<usize>) {
        self.selected = self.from_utf16(range);
        self.reversed = false;
    }

    fn target(&self, range: Option<Range<usize>>) -> Range<usize> {
        range.or_else(|| self.marked.clone()).unwrap_or_else(|| self.selected.clone())
    }

    /// A UTF-8 offset as UTF-16.
    pub fn to_utf16(&self, offset: usize) -> usize {
        self.text[..offset.min(self.text.len())].encode_utf16().count()
    }

    /// A UTF-16 offset as UTF-8, on a character boundary.
    pub fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf16 = 0;
        for (i, ch) in self.text.char_indices() {
            if utf16 >= offset {
                return i;
            }
            utf16 += ch.len_utf16();
        }
        self.text.len()
    }

    /// A UTF-16 range as UTF-8.
    pub fn from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range.start)..self.offset_from_utf16(range.end)
    }

    /// A UTF-8 range as UTF-16.
    pub fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.to_utf16(range.start)..self.to_utf16(range.end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_moving_and_deleting_keep_to_graphemes() {
        let mut b = Buffer::default();
        b.replace(None, "e🙂漢");
        assert_eq!((b.text(), b.caret()), ("e🙂漢", 8));
        assert!(b.backspace());
        assert_eq!(b.text(), "e🙂");
        b.left();
        assert_eq!(b.caret(), 1);
        b.select_to(0);
        assert_eq!((b.selected(), b.reversed()), (0..1, true));
        assert!(b.delete());
        assert_eq!(b.text(), "🙂");
        b.move_to(0);
        assert!(!b.backspace());
        b.replace(None, "a\nb");
        assert_eq!(b.text(), "a b🙂");
    }

    #[test]
    fn the_platform_speaks_utf16() {
        let mut b = Buffer::default();
        b.set("e🙂漢");
        b.select_utf16(&(1..3));
        assert_eq!(b.selected(), 1..5);
        assert_eq!(b.range_to_utf16(&b.selected()), 1..3);
        b.select_utf16(&(3..99));
        assert_eq!(b.selected(), 5..8);
    }

    #[test]
    fn composing_marks_what_the_input_method_is_writing() {
        let mut b = Buffer::default();
        b.set("A🙂Z");
        b.replace_and_mark(Some(1..5), "é🙂", Some(1..3));
        assert_eq!((b.text(), b.marked(), b.selected()), ("Aé🙂Z", Some(1..7), 3..7));
        b.replace_and_mark(None, "漢", Some(1..1));
        assert_eq!((b.text(), b.marked(), b.selected()), ("A漢Z", Some(1..4), 4..4));
        b.replace_and_mark(None, "", Some(0..0));
        assert_eq!((b.text(), b.marked(), b.selected()), ("AZ", None, 1..1));
    }
}
