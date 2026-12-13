//! The Waffle Design System for GPUI: flat paper and ink, solid and hollow dots, one alert
//! colour. Every Flashboard screen draws with these tokens, faces and pieces, so a change to
//! the system is made once, here.
//!
//! The geometry behind the additions of December 2026 (the notched card outline, the
//! unavailable hatch, the safe polygon) is plain arithmetic in [`geometry`], tested without a
//! window; the GPUI pieces only paint what it returns.

pub mod approval;
pub mod button;
pub mod dialog;
pub mod dots;
pub mod field;
pub mod fluid;
pub mod focus;
pub mod fonts;
pub mod geometry;
pub mod hatch;
pub mod hit;
pub mod keycap;
pub mod icon;
pub mod keytext;
pub mod menu;
pub mod motion;
pub mod notch;
pub mod presence;
pub mod seg;
pub mod select;
pub mod sheet;
pub mod split;
pub mod switch;
pub mod tag;
pub mod text;
pub mod theme;
pub mod toast;
pub mod tooltip;
pub mod zoom;

pub use keycap::Caps;
pub use theme::{face, root_font, KeyTone, Mode, Waffle};
pub use zoom::{hairline, Borders, px, set_zoom, unzoomed, viewport, zoom};

/// A key binding with the platform's command key: `secondary!("f")` is `cmd-f` on macOS and
/// `ctrl-f` elsewhere (GPUI's own `secondary-` prefix needs the OS at parse time, which
/// `KeyBinding::new` doesn't pass).
#[macro_export]
macro_rules! secondary {
    ($key:literal) => {
        if cfg!(target_os = "macos") {
            concat!("cmd-", $key)
        } else {
            concat!("ctrl-", $key)
        }
    };
}
