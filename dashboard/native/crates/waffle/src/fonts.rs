//! The bundled typefaces, so the window looks the same on every machine.

use std::borrow::Cow;

use gpui::App;

// The DM Sans files are static instances of a variable font, with its STAT table taken out:
// Windows (DirectWrite) names a face by its STAT axes, so with it "DM Sans" was "DM Sans 14pt",
// never matched the body face's name and fell back to the system font. `flashboard --check-text`
// and the test below catch a face that comes back with one.

/// DM Sans, regular: the body face (the phone page serves it too).
pub const SANS: &[u8] = include_bytes!("../assets/fonts/DMSans-Regular.ttf");
/// DM Sans, medium.
pub const SANS_MEDIUM: &[u8] = include_bytes!("../assets/fonts/DMSans-Medium.ttf");
/// DM Mono, regular: code, paths and commands.
pub const MONO: &[u8] = include_bytes!("../assets/fonts/DMMono-Regular.ttf");
/// Instrument Serif, regular: titles.
pub const SERIF: &[u8] = include_bytes!("../assets/fonts/InstrumentSerif-Regular.ttf");

const FONTS: [&[u8]; 11] = [
    SANS,
    SANS_MEDIUM,
    include_bytes!("../assets/fonts/DMSans-SemiBold.ttf"),
    include_bytes!("../assets/fonts/DMSans-Italic.ttf"),
    include_bytes!("../assets/fonts/DMSans-MediumItalic.ttf"),
    MONO,
    include_bytes!("../assets/fonts/DMMono90-Regular.ttf"),
    include_bytes!("../assets/fonts/DMMono96-Regular.ttf"),
    SERIF,
    include_bytes!("../assets/fonts/InstrumentSerif-Italic.ttf"),
    include_bytes!("../assets/fonts/WaffleMarks-Regular.ttf"),
];

/// Every bundled face, as a text system takes them.
pub fn all() -> Vec<Cow<'static, [u8]>> {
    FONTS.iter().map(|bytes| Cow::Borrowed(*bytes)).collect()
}

/// Registers the bundled faces with the app's text system.
pub fn load(cx: &App) -> gpui::Result<()> {
    cx.text_system().add_fonts(all())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tags in a TrueType file's table directory.
    fn tables(font: &[u8]) -> Vec<[u8; 4]> {
        let count = u16::from_be_bytes([font[4], font[5]]) as usize;
        (0..count).map(|i| font[12 + 16 * i..16 + 16 * i].try_into().unwrap()).collect()
    }

    #[test]
    fn no_bundled_face_is_renamed_by_its_axes_on_windows() {
        for (i, font) in FONTS.iter().enumerate() {
            assert!(!tables(font).contains(b"STAT"), "bundled face {i} has a STAT table: DirectWrite renames it");
        }
    }

    #[test]
    fn the_table_reader_sees_a_stat_table() {
        let mut font = vec![0u8; 28];
        font[4..6].copy_from_slice(&1u16.to_be_bytes());
        font[12..16].copy_from_slice(b"STAT");
        assert_eq!(tables(&font), vec![*b"STAT"]);
    }
}
