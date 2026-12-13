//! Turnout's look, on the Waffle system's faces and spacing: one dark solid background, warm
//! greys, amber only for "needs you", red for failures, green for added lines. No glow, no
//! looping motion.

use gpui::{px, rgb, Global, Pixels, Rgba};

/// The colours.
pub struct Palette;

#[allow(missing_docs)]
impl Palette {
    pub fn text() -> Rgba {
        rgb(0x00EC_E9E2)
    }
    pub fn text2() -> Rgba {
        rgb(0x00A2_9B90)
    }
    pub fn muted() -> Rgba {
        rgb(0x007C_766B)
    }
    pub fn faint() -> Rgba {
        rgb(0x0062_5D54)
    }
    pub fn needs() -> Rgba {
        rgb(0x00D9_A441)
    }
    /// The added colour washed into the well: an added line's background.
    pub fn added_wash() -> Rgba {
        rgb(0x0020_2A20)
    }
    /// The failed colour washed into the well: a removed line's background.
    pub fn removed_wash() -> Rgba {
        rgb(0x002E_1F1C)
    }
    /// The failed colour, dimmed: the border of a failed step's log.
    pub fn failed_line() -> Rgba {
        rgb(0x005A_2E26)
    }
    /// The needs-you colour, lighter: the hover on its button.
    pub fn needs_hover() -> Rgba {
        rgb(0x00E4_B864)
    }
    /// The needs-you colour washed into the surface: the strip of an approval.
    pub fn needs_wash() -> Rgba {
        rgb(0x0030_2A1E)
    }
    pub fn failed() -> Rgba {
        rgb(0x00E5_6E52)
    }
    pub fn added() -> Rgba {
        rgb(0x009C_CB8A)
    }
    pub fn bg() -> Rgba {
        rgb(0x001B_1B1E)
    }
    pub fn chrome() -> Rgba {
        rgb(0x0014_1416)
    }
    pub fn well() -> Rgba {
        rgb(0x0018_181B)
    }
    pub fn surface() -> Rgba {
        rgb(0x0020_2023)
    }
    pub fn raised() -> Rgba {
        rgb(0x0026_2529)
    }
    pub fn hover() -> Rgba {
        rgb(0x002E_2D31)
    }
    pub fn line() -> Rgba {
        rgb(0x002C_2B28)
    }
    pub fn line_strong() -> Rgba {
        rgb(0x003A_3833)
    }
}

/// The faces, as registered from the bundled files.
pub mod face {
    /// Body text.
    pub const SANS: &str = "DM Sans";
    /// Code, paths, commands.
    pub const MONO: &str = "DM Mono";
    /// Headlines.
    pub const SERIF: &str = "Instrument Serif";
}

/// The text size setting: every size in the app scales with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextSize {
    Small,
    #[default]
    Default,
    Large,
    Larger,
}

impl TextSize {
    /// Every size, smallest first.
    pub const ALL: [TextSize; 4] = [
        TextSize::Small,
        TextSize::Default,
        TextSize::Large,
        TextSize::Larger,
    ];

    /// Its name in Settings.
    pub fn label(self) -> &'static str {
        match self {
            TextSize::Small => "Small",
            TextSize::Default => "Default",
            TextSize::Large => "Large",
            TextSize::Larger => "Larger",
        }
    }

    /// The body size in px.
    pub fn body(self) -> f32 {
        match self {
            TextSize::Small => 12.0,
            TextSize::Default => 13.0,
            TextSize::Large => 15.0,
            TextSize::Larger => 17.0,
        }
    }

    /// One step larger, if there is one.
    pub fn larger(self) -> Self {
        let i = Self::ALL.iter().position(|s| *s == self).unwrap_or(1);
        Self::ALL.get(i.saturating_add(1)).copied().unwrap_or(self)
    }

    /// One step smaller, if there is one.
    pub fn smaller(self) -> Self {
        let i = Self::ALL.iter().position(|s| *s == self).unwrap_or(1);
        Self::ALL.get(i.saturating_sub(1)).copied().unwrap_or(self)
    }
}

/// Sizes for the current text size: 13 body, 12 small, 26 headline, 12 mono at Default.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Type {
    pub size: TextSize,
}

impl Global for Type {}

impl Type {
    fn scale(self, at_default: f32) -> Pixels {
        px(at_default * self.size.body() / 13.0)
    }

    /// Body text.
    pub fn body(self) -> Pixels {
        self.scale(13.0)
    }
    /// Small text: labels, meta.
    pub fn small(self) -> Pixels {
        self.scale(12.0)
    }
    /// Code.
    pub fn mono(self) -> Pixels {
        self.scale(12.0)
    }
    /// The serif headline.
    pub fn headline(self) -> Pixels {
        self.scale(26.0)
    }
    /// An icon beside body text: 1.25 times its size.
    pub fn icon(self) -> Pixels {
        self.scale(16.0)
    }
    /// A control's height.
    pub fn control(self) -> Pixels {
        self.scale(28.0)
    }
    /// Any length that follows the text size.
    pub fn len(self, at_default: f32) -> Pixels {
        self.scale(at_default)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_step_and_stop_at_the_ends() {
        assert_eq!(TextSize::Default.larger(), TextSize::Large);
        assert_eq!(TextSize::Larger.larger(), TextSize::Larger);
        assert_eq!(TextSize::Small.smaller(), TextSize::Small);
    }

    #[test]
    fn everything_scales_with_the_body_size() {
        let t = Type {
            size: TextSize::Larger,
        };
        assert_eq!(t.headline(), px(34.0));
        assert_eq!(t.control(), px(28.0 * 17.0 / 13.0));
    }
}
