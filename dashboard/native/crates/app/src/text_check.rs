//! `flashboard --check-text`: whether this build turns letters into pixels with the bundled
//! faces. A platform built without its text system (macOS without gpui_platform's `font-kit`)
//! still opens windows and draws every shape, but no letter; this catches it on the built
//! binary, in CI and before a release, without a screen.

use gpui::{font, point, px, FontId, PlatformTextSystem, RenderGlyphParams};
use waffle::{face, fonts};

/// The faces whose letters every page draws.
const FACES: [&str; 3] = [face::SANS, face::MONO, face::SERIF];

/// The system's own interface face, which GPUI falls back to when a face isn't found.
const SYSTEM_FACE: &str = ".SystemUIFont";

/// Whether a bundled face that can't be selected is only a warning: on Windows, DirectWrite
/// doesn't select the in-memory faces yet, so the app draws its text in the system face there.
const MISSING_FACE_WARNS: bool = cfg!(target_os = "windows");

/// What the check found when letters draw: the bundled faces that weren't found (only ever
/// non-empty where [`MISSING_FACE_WARNS`]).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Drawn {
    /// Bundled faces the text system couldn't select, with why.
    pub missing: Vec<String>,
}

/// Whether `text` draws letters: a letter of each bundled face, or, for a face it can't
/// select where that only warns, a letter of the system face instead. A letter that draws no
/// pixels always fails: that build has no text system.
pub fn draws(text: &dyn PlatformTextSystem, missing_face_warns: bool) -> Result<Drawn, String> {
    text.add_fonts(fonts::all()).map_err(|why| format!("the bundled fonts don't load: {why}"))?;
    let mut drawn = Drawn::default();
    for family in FACES {
        match text.font_id(&font(family)) {
            Ok(id) => letter(text, id, family)?,
            Err(why) if missing_face_warns => {
                drawn.missing.push(format!("{family} isn't found ({why})"));
                let id = text.font_id(&font(SYSTEM_FACE)).map_err(|why| format!("neither {family} nor the system face is found: {why}"))?;
                letter(text, id, SYSTEM_FACE)?;
            }
            Err(why) => return Err(format!("{family} isn't found: {why}")),
        }
    }
    Ok(drawn)
}

/// Whether the letter A of `id` (named `family`) draws any pixels.
fn letter(text: &dyn PlatformTextSystem, id: FontId, family: &str) -> Result<(), String> {
    let glyph = text.glyph_for_char(id, 'A').ok_or_else(|| format!("{family} has no letter A"))?;
    let params = RenderGlyphParams {
        font_id: id,
        glyph_id: glyph,
        font_size: px(16.0),
        subpixel_variant: point(0, 0),
        scale_factor: 2.0,
        is_emoji: false,
        subpixel_rendering: false,
        dilation: 0,
    };
    let bounds = text.glyph_raster_bounds(&params).map_err(|why| format!("{family} can't be drawn: {why}"))?;
    if bounds.size.width.0 <= 0 || bounds.size.height.0 <= 0 {
        return Err(format!("{family} draws no pixels: this build has no text system"));
    }
    Ok(())
}

/// Runs [`draws`] on this system's text system and exits: 0 when letters draw, 1 when not. On
/// Windows only a windowed platform has a text system (DirectWrite); elsewhere the headless one
/// has the same one the window uses.
pub fn run_and_exit() -> ! {
    let platform = gpui_platform::current_platform(!cfg!(target_os = "windows"));
    match draws(platform.text_system().as_ref(), MISSING_FACE_WARNS) {
        Ok(drawn) => {
            for missing in &drawn.missing {
                eprintln!("flashboard: warning: {missing}; its text draws in the system face");
            }
            println!("flashboard: text draws ({})", FACES.join(", "));
            std::process::exit(0)
        }
        Err(why) => {
            eprintln!("flashboard: {why}");
            std::process::exit(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_platform_without_a_text_system_is_caught_even_where_missing_faces_warn() {
        for warns in [false, true] {
            let why = draws(&gpui::NoopTextSystem::new(), warns).unwrap_err();
            assert!(why.contains("draws no pixels"), "{why}");
        }
    }
}
