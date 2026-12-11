//! `flashboard --check-text`: whether this build turns the bundled faces' letters into pixels.
//! A platform built without its text system (macOS without gpui_platform's `font-kit`) still
//! opens windows and draws every shape, but no letter; this catches it on the built binary, in
//! CI and before a release, without a screen.

use gpui::{font, point, px, PlatformTextSystem, RenderGlyphParams};
use waffle::{face, fonts};

/// The faces whose letters every page draws.
const FACES: [&str; 3] = [face::SANS, face::MONO, face::SERIF];

/// Whether `text` draws a letter of each bundled face, or what it can't do.
pub fn draws(text: &dyn PlatformTextSystem) -> Result<(), String> {
    text.add_fonts(fonts::all()).map_err(|why| format!("the bundled fonts don't load: {why}"))?;
    // TEMPORARY diagnostic for the Windows failure: what the text system sees after loading.
    let names = text.all_font_names();
    eprintln!("diag: {} font names; bundled-looking: {:?}", names.len(), names.iter().filter(|n| n.contains("DM") || n.contains("Instrument") || n.contains("Waffle")).collect::<Vec<_>>());
    for family in ["DM Sans", "DM Mono", "Instrument Serif", "Waffle Marks", "Segoe UI", "Arial"] {
        eprintln!("diag: font_id({family:?}) = {:?}", text.font_id(&font(family)).map(|id| id.0));
    }
    for family in FACES {
        let id = text.font_id(&font(family)).map_err(|why| format!("{family} isn't found: {why}"))?;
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
    }
    Ok(())
}

/// Runs [`draws`] on this system's text system and exits: 0 when letters draw, 1 when not. On
/// Windows only a windowed platform has a text system (DirectWrite); elsewhere the headless one
/// has the same one the window uses.
pub fn run_and_exit() -> ! {
    let platform = gpui_platform::current_platform(!cfg!(target_os = "windows"));
    match draws(platform.text_system().as_ref()) {
        Ok(()) => {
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
    fn a_platform_without_a_text_system_is_caught() {
        let why = draws(&gpui::NoopTextSystem::new()).unwrap_err();
        assert!(why.contains("draws no pixels"), "{why}");
    }
}
