//! A one-line text buffer: the text, the selection and the text an input method is composing,
//! with every edit a field makes. Offsets are UTF-8 byte offsets on grapheme boundaries; the
//! platform's UTF-16 offsets are turned into them here. The edits are the text area's too
//! ([`super::edit::Editor`]); here a line break becomes a space.

use super::edit::{Editor, OneLine};

/// The text of a one-line field and where its caret is.
pub type Buffer = Editor<OneLine>;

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
