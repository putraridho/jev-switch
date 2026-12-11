//! Right-to-left detection: a paragraph takes the direction of its first strong letter (the
//! web's `dir="auto"`), so an Arabic reply sits on the right and a mixed English message stays
//! left-to-right.

/// Which way a paragraph runs.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub enum Direction {
    /// Left to right: the first strong letter is Latin, Greek, Cyrillic, CJK…, or there is none.
    #[default]
    Ltr,
    /// Right to left: the first strong letter is Hebrew, Arabic, Syriac, Thaana, N'Ko…
    Rtl,
}

/// The strength of one character for the paragraph's direction.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Strength {
    Ltr,
    Rtl,
    Weak,
}

/// The blocks of the right-to-left scripts (Unicode bidi classes R and AL), as code point
/// ranges, inclusive.
const RTL_BLOCKS: [(u32, u32); 5] = [
    (0x0590, 0x08FF),   // Hebrew, Arabic, Syriac, Arabic Supplement, Thaana, N'Ko, Samaritan, Mandaic, Arabic Extended
    (0xFB1D, 0xFDFF),   // Hebrew and Arabic presentation forms A
    (0xFE70, 0xFEFF),   // Arabic presentation forms B
    (0x10800, 0x10FFF), // Cypriot to Old Hungarian, Hanifi Rohingya…
    (0x1E800, 0x1EFFF), // Mende Kikakui, Adlam, Arabic mathematical letters
];

#[inline]
fn strength(c: char) -> Strength {
    if c.is_ascii() {
        return if c.is_ascii_alphabetic() { Strength::Ltr } else { Strength::Weak };
    }
    if !c.is_alphabetic() {
        // Digits (Arabic-Indic too), punctuation, symbols, marks and spaces are weak or neutral.
        return Strength::Weak;
    }
    let code = c as u32;
    if RTL_BLOCKS.iter().any(|&(lo, hi)| (lo..=hi).contains(&code)) {
        Strength::Rtl
    } else {
        Strength::Ltr
    }
}

/// The direction of the first strong letter in `text`, if it has one.
pub fn first_strong(text: &str) -> Option<Direction> {
    // Fast path: plain ASCII decides on its first letter without decoding.
    for (at, byte) in text.bytes().enumerate() {
        if byte.is_ascii_alphabetic() {
            return Some(Direction::Ltr);
        }
        if !byte.is_ascii() {
            return text[at..].chars().find_map(|c| match strength(c) {
                Strength::Ltr => Some(Direction::Ltr),
                Strength::Rtl => Some(Direction::Rtl),
                Strength::Weak => None,
            });
        }
    }
    None
}

/// The direction of `text`: that of its first strong letter, left-to-right when it has none.
pub fn direction_of(text: &str) -> Direction {
    first_strong(text).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_strong_letter_decides() {
        assert_eq!(direction_of("أضف زرًا للوضع الداكن"), Direction::Rtl);
        assert_eq!(direction_of("Thanks. Now the tray window too — חלון המגש"), Direction::Ltr);
        assert_eq!(direction_of("תוסיף את אותו מתג"), Direction::Rtl);
        assert_eq!(direction_of("١. شغّلت اختبارات"), Direction::Rtl, "Arabic-Indic digits are weak");
        assert_eq!(direction_of("12 — «settings.json»"), Direction::Ltr, "Latin letters after weak ones");
        assert_eq!(direction_of("Ελληνικά"), Direction::Ltr);
        assert_eq!(direction_of("日本語"), Direction::Ltr);
    }

    #[test]
    fn no_strong_letter_is_left_to_right() {
        assert_eq!(first_strong("123 … 42%"), None);
        assert_eq!(direction_of(""), Direction::Ltr);
    }
}
