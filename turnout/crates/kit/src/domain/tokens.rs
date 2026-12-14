//! Turnout colour tokens, status states, provider marks and typography scale choices.

/// An RGBA colour in 8-bit sRGB channels, pure of any graphics crate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba8 {
    /// Red channel (0..=255).
    pub r: u8,
    /// Green channel (0..=255).
    pub g: u8,
    /// Blue channel (0..=255).
    pub b: u8,
    /// Alpha channel (0..=255).
    pub a: u8,
}

impl Rgba8 {
    /// Opaque sRGB colour from a 24-bit `0xRRGGBB` literal.
    pub const fn hex(rgb: u32) -> Self {
        Self { r: ((rgb >> 16) & 0xFF) as u8, g: ((rgb >> 8) & 0xFF) as u8, b: (rgb & 0xFF) as u8, a: 255 }
    }

    /// Translucent sRGB colour from a 24-bit `0xRRGGBB` literal and a `0..=255` alpha.
    pub const fn hex_alpha(rgb: u32, a: u8) -> Self {
        Self { r: ((rgb >> 16) & 0xFF) as u8, g: ((rgb >> 8) & 0xFF) as u8, b: (rgb & 0xFF) as u8, a }
    }

    /// Transparent black (`rgba(0,0,0,0)`).
    pub const TRANSPARENT: Self = Self { r: 0, g: 0, b: 0, a: 0 };
}

/// Which palette mode Turnout draws in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeMode {
    /// Waffle dark (`#1B1B1E`), Turnout's primary surface.
    #[default]
    Dark,
    /// Waffle light paper (`#F7F5F0`).
    Light,
    /// Follow the host desktop's appearance.
    System,
}

impl ThemeMode {
    /// Parses `"dark"`, `"light"` or `"system"` (case-insensitive).
    pub fn parse(raw: &str) -> Option<Self> {
        if raw.eq_ignore_ascii_case("dark") {
            Some(Self::Dark)
        } else if raw.eq_ignore_ascii_case("light") {
            Some(Self::Light)
        } else if raw.eq_ignore_ascii_case("system") {
            Some(Self::System)
        } else {
            None
        }
    }

    /// Display label in Settings › Appearance.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Dark => "Dark",
            Self::System => "System",
        }
    }
}

/// Every surface, ink and semantic accent colour in Turnout (`Turnout.tsx`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tokens {
    /// Primary foreground ink (`#ECE9E2`).
    pub text: Rgba8,
    /// Secondary foreground ink (`#A29B90`).
    pub text2: Rgba8,
    /// Muted foreground ink (`#7C766B`).
    pub muted: Rgba8,
    /// Faint metadata ink (`#625D54`).
    pub faint: Rgba8,
    /// Needs-attention amber (`#D9A441`).
    pub needs: Rgba8,
    /// Failure / removal coral (`#E56E52`).
    pub failed: Rgba8,
    /// Added-lines sage green (`#9CCB8A`).
    pub added: Rgba8,
    /// Main canvas background (`#1B1B1E`).
    pub bg: Rgba8,
    /// Side rails and titlebar chrome (`#141416`).
    pub chrome: Rgba8,
    /// Inset log/code well (`#18181B`).
    pub well: Rgba8,
    /// Card, menu and composer surface (`#202023`).
    pub surface: Rgba8,
    /// Raised row, chip and user bubble (`#262529`).
    pub raised: Rgba8,
    /// Hovered / active pill (`#2E2D31`).
    pub hover: Rgba8,
    /// Hairline divider (`#2C2B28`).
    pub line: Rgba8,
    /// Prominent control border (`#3A3833`).
    pub line_strong: Rgba8,
    /// Outer window border (`#34332F`).
    pub window_border: Rgba8,
    /// Traffic light circle fill (`#3A3A3F`).
    pub traffic_dot: Rgba8,
}

impl Tokens {
    /// Turnout's canonical dark token table (`Turnout.tsx`).
    pub const DARK: Self = Self {
        text: Rgba8::hex(0xECE9E2),
        text2: Rgba8::hex(0xA29B90),
        muted: Rgba8::hex(0x7C766B),
        faint: Rgba8::hex(0x625D54),
        needs: Rgba8::hex(0xD9A441),
        failed: Rgba8::hex(0xE56E52),
        added: Rgba8::hex(0x9CCB8A),
        bg: Rgba8::hex(0x1B1B1E),
        chrome: Rgba8::hex(0x141416),
        well: Rgba8::hex(0x18181B),
        surface: Rgba8::hex(0x202023),
        raised: Rgba8::hex(0x262529),
        hover: Rgba8::hex(0x2E2D31),
        line: Rgba8::hex(0x2C2B28),
        line_strong: Rgba8::hex(0x3A3833),
        window_border: Rgba8::hex(0x34332F),
        traffic_dot: Rgba8::hex(0x3A3A3F),
    };

    /// Turnout's Waffle-light counterpart for Settings › Appearance (`Light`).
    pub const LIGHT: Self = Self {
        text: Rgba8::hex(0x1C1B18),
        text2: Rgba8::hex(0x5E594F),
        muted: Rgba8::hex(0x7B756A),
        faint: Rgba8::hex(0x9C9588),
        needs: Rgba8::hex(0xB87E14),
        failed: Rgba8::hex(0xC8482B),
        added: Rgba8::hex(0x3D7A2E),
        bg: Rgba8::hex(0xF7F5F0),
        chrome: Rgba8::hex(0xEFECE4),
        well: Rgba8::hex(0xF2EFE8),
        surface: Rgba8::hex(0xFFFFFF),
        raised: Rgba8::hex(0xEAE6DC),
        hover: Rgba8::hex(0xE2DDD2),
        line: Rgba8::hex(0xDDD8CC),
        line_strong: Rgba8::hex(0xC7C1B3),
        window_border: Rgba8::hex(0xCFC9BB),
        traffic_dot: Rgba8::hex(0xC7C1B3),
    };

    /// Picks the token table for `mode` (`System` resolves to `Dark` unless host light is requested).
    pub const fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Self::LIGHT,
            ThemeMode::Dark | ThemeMode::System => Self::DARK,
        }
    }
}

/// Session, turn or worker status dot state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    /// Actively working on a turn or step.
    Working,
    /// Waiting on user approval or an answer.
    Needs,
    /// Stopped on an error or failed check.
    Failed,
    /// Finished cleanly.
    Done,
    /// Inactive session with no dot drawn.
    #[default]
    Idle,
}

impl Status {
    /// The dot fill colour in `tokens`.
    pub const fn dot_color(self, tokens: &Tokens) -> Rgba8 {
        match self {
            Self::Working => tokens.text,
            Self::Needs => tokens.needs,
            Self::Failed => tokens.failed,
            Self::Done => tokens.muted,
            Self::Idle => Rgba8::TRANSPARENT,
        }
    }

    /// Turn header status label (`TurnHeader`).
    pub const fn turn_label(self) -> &'static str {
        match self {
            Self::Working => "Working",
            Self::Needs => "Needs you",
            Self::Failed => "Stopped",
            Self::Done => "Done",
            Self::Idle => "",
        }
    }
}

/// A provider or routing mark drawn in a `1.25em` square.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProviderMark {
    /// Automatic routing (`auto` dot icon).
    #[default]
    Auto,
    /// Anthropic Claude.
    Claude,
    /// OpenAI Codex.
    Codex,
    /// Google Antigravity.
    Antigravity,
    /// DeepSeek.
    DeepSeek,
    /// xAI Grok.
    Grok,
}

/// Visual variant of `TurnoutButton`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    /// High-emphasis filled ink button.
    Primary,
    /// Bordered neutral button.
    #[default]
    Secondary,
    /// Borderless subtle button.
    Ghost,
    /// Amber filled button when an action awaits the user.
    Attention,
    /// Red-bordered destructive button.
    Danger,
}

/// Conversation text scale preset (`Settings › Appearance`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextSize {
    /// 12 px body.
    Small,
    /// 13 px body.
    #[default]
    Default,
    /// 15 px body.
    Large,
    /// 17 px body.
    Larger,
}

impl TextSize {
    /// All four text-size presets in display order.
    pub const ALL: [Self; 4] = [Self::Small, Self::Default, Self::Large, Self::Larger];

    /// Display name (`Small`, `Default`, `Large`, `Larger`).
    pub const fn name(self) -> &'static str {
        match self {
            Self::Small => "Small",
            Self::Default => "Default",
            Self::Large => "Large",
            Self::Larger => "Larger",
        }
    }

    /// Body font size in logical pixels.
    pub const fn px(self) -> u16 {
        match self {
            Self::Small => 12,
            Self::Default => 13,
            Self::Large => 15,
            Self::Larger => 17,
        }
    }
}

/// List and conversation density (`Settings › Appearance`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Spacing {
    /// Tighter vertical rhythm.
    Compact,
    /// Default Turnout spacing.
    #[default]
    Comfortable,
}

impl Spacing {
    /// Display label (`Compact` or `Comfortable`).
    pub const fn label(self) -> &'static str {
        match self {
            Self::Compact => "Compact",
            Self::Comfortable => "Comfortable",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_tokens_match_spec_hex_values() {
        assert_eq!(Tokens::DARK.bg, Rgba8 { r: 0x1B, g: 0x1B, b: 0x1E, a: 255 });
        assert_eq!(Tokens::DARK.chrome, Rgba8 { r: 0x14, g: 0x14, b: 0x16, a: 255 });
        assert_eq!(Tokens::DARK.needs, Rgba8 { r: 0xD9, g: 0xA4, b: 0x41, a: 255 });
        assert_eq!(Tokens::DARK.failed, Rgba8 { r: 0xE5, g: 0x6E, b: 0x52, a: 255 });
        assert_eq!(Tokens::DARK.added, Rgba8 { r: 0x9C, g: 0xCB, b: 0x8A, a: 255 });
    }

    #[test]
    fn theme_mode_parses_case_insensitively() {
        assert_eq!(ThemeMode::parse("Dark"), Some(ThemeMode::Dark));
        assert_eq!(ThemeMode::parse("light"), Some(ThemeMode::Light));
        assert_eq!(ThemeMode::parse("SYSTEM"), Some(ThemeMode::System));
        assert_eq!(ThemeMode::parse("neon"), None);
    }

    #[test]
    fn text_sizes_cover_all_four_steps() {
        let sizes: Vec<(&str, u16)> = TextSize::ALL.into_iter().map(|s| (s.name(), s.px())).collect();
        assert_eq!(sizes, vec![("Small", 12), ("Default", 13), ("Large", 15), ("Larger", 17)]);
    }
}
