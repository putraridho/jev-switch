//! Masking: a bullet for every character (grapheme) of a secret, and the maps between a
//! byte offset in the text and one in the bullets. Pure.

use unicode_segmentation::UnicodeSegmentation as _;

/// What a masked field draws for one character.
const BULLET: &str = "\u{2022}";

/// A bullet for each grapheme of `text`.
pub(super) fn bullets(text: &str) -> String {
    BULLET.repeat(text.graphemes(true).count())
}

/// Where byte `offset` of `text` lands in its bullets.
pub(super) fn shown_offset(text: &str, offset: usize) -> usize {
    let end = offset.min(text.len());
    text.grapheme_indices(true).take_while(|(at, _)| *at < end).count() * BULLET.len()
}

/// The byte offset in `text` of byte `index` in its bullets (to the nearest character start).
pub(super) fn text_offset(text: &str, index: usize) -> usize {
    let n = index / BULLET.len();
    text.grapheme_indices(true).nth(n).map_or(text.len(), |(at, _)| at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_bullet_per_character() {
        assert_eq!(bullets("sk-1"), "\u{2022}".repeat(4));
        assert_eq!(bullets(""), "");
        assert_eq!(bullets("e\u{301}x"), "\u{2022}\u{2022}");
    }

    #[test]
    fn offsets_map_both_ways() {
        let text = "ab\u{e9}d";
        assert_eq!(shown_offset(text, 0), 0);
        assert_eq!(shown_offset(text, 2), 6);
        assert_eq!(shown_offset(text, text.len()), 12);
        assert_eq!(text_offset(text, 6), 2);
        assert_eq!(text_offset(text, 12), text.len());
        assert_eq!(text_offset(text, 100), text.len());
    }
}
