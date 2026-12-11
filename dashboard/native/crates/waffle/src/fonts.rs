//! The bundled typefaces, so the window looks the same on every machine.

use std::borrow::Cow;

use gpui::App;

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
