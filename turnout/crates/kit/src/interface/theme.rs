//! Turnout GPUI colour palette (`Hsla`) and bundled font family constants.

use gpui::{Hsla, Rgba};

use crate::domain::tokens::{Rgba8, Status, ThemeMode, Tokens};

/// Bundled body typeface family name.
pub const SANS: &str = "DM Sans";
/// Bundled monospace typeface family name.
pub const MONO: &str = "DM Mono";
/// Bundled display serif typeface family name.
pub const SERIF: &str = "Instrument Serif";

/// Converts a pure domain `Rgba8` colour into GPUI's `Hsla`.
pub fn hsla(c: Rgba8) -> Hsla {
    Hsla::from(Rgba {
        r: f32::from(c.r) / 255.0,
        g: f32::from(c.g) / 255.0,
        b: f32::from(c.b) / 255.0,
        a: f32::from(c.a) / 255.0,
    })
}

/// Resolved GPUI `Hsla` palette for Turnout views.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    /// Underlying pure domain tokens.
    pub raw: Tokens,
    /// Primary foreground ink.
    pub text: Hsla,
    /// Secondary foreground ink.
    pub text2: Hsla,
    /// Muted foreground ink.
    pub muted: Hsla,
    /// Faint metadata ink.
    pub faint: Hsla,
    /// Needs-attention amber.
    pub needs: Hsla,
    /// Failure / removal coral.
    pub failed: Hsla,
    /// Added-lines sage green.
    pub added: Hsla,
    /// Main window background.
    pub bg: Hsla,
    /// Side rails and titlebar chrome.
    pub chrome: Hsla,
    /// Inset code/log well.
    pub well: Hsla,
    /// Card, menu and composer surface.
    pub surface: Hsla,
    /// Raised row, chip and user bubble.
    pub raised: Hsla,
    /// Hovered / active pill.
    pub hover: Hsla,
    /// Hairline divider.
    pub line: Hsla,
    /// Prominent control border.
    pub line_strong: Hsla,
    /// Outer window border.
    pub window_border: Hsla,
    /// Traffic light circle fill.
    pub traffic_dot: Hsla,
}

impl Palette {
    /// Builds a GPUI `Palette` from pure `Tokens`.
    pub fn from_tokens(t: Tokens) -> Self {
        Self {
            raw: t,
            text: hsla(t.text),
            text2: hsla(t.text2),
            muted: hsla(t.muted),
            faint: hsla(t.faint),
            needs: hsla(t.needs),
            failed: hsla(t.failed),
            added: hsla(t.added),
            bg: hsla(t.bg),
            chrome: hsla(t.chrome),
            well: hsla(t.well),
            surface: hsla(t.surface),
            raised: hsla(t.raised),
            hover: hsla(t.hover),
            line: hsla(t.line),
            line_strong: hsla(t.line_strong),
            window_border: hsla(t.window_border),
            traffic_dot: hsla(t.traffic_dot),
        }
    }

    /// Turnout's canonical dark palette.
    pub fn dark() -> Self {
        Self::from_tokens(Tokens::DARK)
    }

    /// Palette for `mode`.
    pub fn for_mode(mode: ThemeMode) -> Self {
        Self::from_tokens(Tokens::for_mode(mode))
    }

    /// Status dot colour in GPUI `Hsla`.
    pub fn status_dot(&self, status: Status) -> Hsla {
        hsla(status.dot_color(&self.raw))
    }

    /// Semantic colour for a usage percentage (`< 75%` neutral ink, `75–94%` amber/orange, `>= 95%` coral red).
    pub fn usage_tone(&self, percent: u8) -> Hsla {
        if percent >= 95 {
            self.failed
        } else if percent >= 75 {
            self.needs
        } else {
            self.text
        }
    }

    /// Translucent tint of `rgb` (`0xRRGGBB`) with `alpha` (`0.0..=1.0`).
    pub fn rgba_hex(rgb: u32, alpha: f32) -> Hsla {
        let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        hsla(Rgba8::hex_alpha(rgb, a))
    }
}

impl Default for Palette {
    fn default() -> Self {
        Self::dark()
    }
}
