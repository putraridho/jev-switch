//! Bundled typefaces (`DM Sans`, `DM Mono`, `Instrument Serif`), shared with Waffle's font files.

use std::borrow::Cow;

use gpui::App;

/// DM Sans Regular (400).
pub const SANS: &[u8] = include_bytes!("../../../../../dashboard/native/crates/waffle/assets/fonts/DMSans-Regular.ttf");
/// DM Sans Medium (500).
pub const SANS_MEDIUM: &[u8] = include_bytes!("../../../../../dashboard/native/crates/waffle/assets/fonts/DMSans-Medium.ttf");
/// DM Sans SemiBold (600).
pub const SANS_SEMIBOLD: &[u8] = include_bytes!("../../../../../dashboard/native/crates/waffle/assets/fonts/DMSans-SemiBold.ttf");
/// DM Mono Regular (400).
pub const MONO: &[u8] = include_bytes!("../../../../../dashboard/native/crates/waffle/assets/fonts/DMMono-Regular.ttf");
/// Instrument Serif Regular (400).
pub const SERIF: &[u8] = include_bytes!("../../../../../dashboard/native/crates/waffle/assets/fonts/InstrumentSerif-Regular.ttf");

const FONTS: [&[u8]; 8] = [
    SANS,
    SANS_MEDIUM,
    SANS_SEMIBOLD,
    include_bytes!("../../../../../dashboard/native/crates/waffle/assets/fonts/DMSans-Italic.ttf"),
    include_bytes!("../../../../../dashboard/native/crates/waffle/assets/fonts/DMSans-MediumItalic.ttf"),
    MONO,
    SERIF,
    include_bytes!("../../../../../dashboard/native/crates/waffle/assets/fonts/InstrumentSerif-Italic.ttf"),
];

/// Every bundled typeface ready for GPUI's text system.
pub fn all() -> Vec<Cow<'static, [u8]>> {
    FONTS.iter().map(|bytes| Cow::Borrowed(*bytes)).collect()
}

/// Registers every bundled typeface with `cx`'s text system.
pub fn load(cx: &App) -> gpui::Result<()> {
    cx.text_system().add_fonts(all())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables(font: &[u8]) -> Vec<[u8; 4]> {
        let count = u16::from_be_bytes([font[4], font[5]]) as usize;
        (0..count).map(|i| font[12 + 16 * i..16 + 16 * i].try_into().unwrap()).collect()
    }

    #[test]
    fn bundled_faces_carry_no_stat_table() {
        for (i, font) in FONTS.iter().enumerate() {
            assert!(!tables(font).contains(b"STAT"), "bundled face {i} has a STAT table");
        }
    }
}
