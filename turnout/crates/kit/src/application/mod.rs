//! Turnout design-kit ports: clipboard and window-level theme preferences.

use crate::domain::tokens::{Spacing, TextSize, ThemeMode};

/// Appearance preferences shared across Turnout windows (`Settings › Appearance`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AppearanceSettings {
    /// Active colour mode.
    pub mode: ThemeMode,
    /// Conversation text scale preset.
    pub text_size: TextSize,
    /// List and conversation spacing density.
    pub spacing: Spacing,
}
