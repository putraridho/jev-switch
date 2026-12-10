//! The status mark beside a provider, a server or a source: a glyph and a tone, never colour
//! alone ("✓ Connected", "◌ Signed out", "✗ Failed").

/// Where something stands.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Health {
    /// Working.
    Ok,
    /// Needs the user: signed out, needs sign-in.
    NeedsYou,
    /// Failed.
    Failed,
    /// Turned off.
    Off,
    /// Can't be known.
    Unknown,
    /// Being checked.
    Checking,
    /// Nothing to read.
    None,
    /// Not installed.
    Missing,
    /// Changed on disk.
    Changed,
}

/// The colour a mark takes, by meaning.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tone {
    /// The added green.
    Added,
    /// The stale amber.
    Stale,
    /// The alert red.
    Alert,
    /// Muted.
    Muted,
    /// Faint.
    Faint,
}

impl Health {
    /// Its glyph.
    pub fn glyph(self) -> &'static str {
        match self {
            Self::Ok => "✓",
            Self::NeedsYou => "◌",
            Self::Failed => "✗",
            Self::Off | Self::Missing => "○",
            Self::Unknown | Self::None => "·",
            Self::Checking => "●",
            Self::Changed => "◆",
        }
    }

    /// Its tone.
    pub fn tone(self) -> Tone {
        match self {
            Self::Ok => Tone::Added,
            Self::NeedsYou | Self::Changed => Tone::Stale,
            Self::Failed => Tone::Alert,
            Self::Off | Self::Unknown | Self::Checking | Self::Missing => Tone::Muted,
            Self::None => Tone::Faint,
        }
    }
}
