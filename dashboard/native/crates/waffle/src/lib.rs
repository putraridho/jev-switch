//! The Waffle Design System for GPUI: flat paper and ink, solid and hollow dots, one alert
//! colour. Every Flashboard screen draws with these tokens, faces and pieces, so a change to
//! the system is made once, here.
//!
//! The geometry behind the additions of December 2026 (the notched card outline, the
//! unavailable hatch, the safe polygon) is plain arithmetic in [`geometry`], tested without a
//! window; the GPUI pieces only paint what it returns.

pub mod button;
pub mod dialog;
pub mod fluid;
pub mod fonts;
pub mod geometry;
pub mod hatch;
pub mod hit;
pub mod icon;
pub mod menu;
pub mod notch;
pub mod seg;
pub mod switch;
pub mod tag;
pub mod text;
pub mod theme;

pub use theme::{face, root_font, Mode, Waffle};
