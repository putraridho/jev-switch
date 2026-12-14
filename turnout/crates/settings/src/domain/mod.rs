//! Pure Turnout first-run setup and Settings domain models.

use turnout_kit::{Spacing, TextSize, ThemeMode};

/// Left-hand navigation sections of the Turnout `Settings` window (`7.1`, `7.2`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsSection {
    /// Text size, code font, theme and spacing.
    #[default]
    Appearance,
    /// Connected providers and routing rules.
    ModelsAndRouting,
    /// Command and edit permission policy.
    Approvals,
    /// Workspace folders.
    Folders,
    /// Keyboard shortcuts.
    Shortcuts,
    /// Release notes read from `CHANGELOG.md`.
    WhatsNew,
    /// Version and diagnostics.
    About,
}

impl SettingsSection {
    /// All seven navigation pages in display order.
    pub const ALL: [Self; 7] = [
        Self::Appearance,
        Self::ModelsAndRouting,
        Self::Approvals,
        Self::Folders,
        Self::Shortcuts,
        Self::WhatsNew,
        Self::About,
    ];

    /// Sidebar navigation label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Appearance => "Appearance",
            Self::ModelsAndRouting => "Models and routing",
            Self::Approvals => "Approvals",
            Self::Folders => "Folders",
            Self::Shortcuts => "Shortcuts",
            Self::WhatsNew => "What's new",
            Self::About => "About",
        }
    }
}

/// One release entry shown in `Settings › What's new` (`TurnoutRelease`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseEntry {
    /// Version string (`1.51.1`).
    pub version: String,
    /// Optional status note (`You're on this one`).
    pub meta: String,
    /// Human-readable release bullets.
    pub lines: Vec<String>,
}

/// One provider row in step `1 · Models` of `First run`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupModelRow {
    /// Provider display name.
    pub label: String,
    /// Plan/origin note (`Max 5x · from jev-code`).
    pub detail: String,
    /// Whether credentials were found (`✓` vs hollow `○`).
    pub connected: bool,
    /// Optional setup button label (`Sign in`, `Add key`).
    pub action: Option<String>,
}

/// One radio option card in step `3 · When the AI wants to do something` of `First run`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApprovalChoice {
    /// Choice title (`Ask before changes`).
    pub label: String,
    /// Choice description.
    pub hint: String,
    /// Selected state.
    pub selected: bool,
}

/// Model of the `1.1 · First run` setup window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FirstRunModel {
    /// Centred window title (`Turnout`).
    pub window_title: String,
    /// Welcome serif heading.
    pub intro_title: String,
    /// Welcome subtitle paragraph.
    pub intro_text: String,
    /// Step 1 count note.
    pub models_meta: String,
    /// Step 1 footer note.
    pub models_note: String,
    /// Step 1 provider rows.
    pub models: Vec<SetupModelRow>,
    /// Step 2 folder basename.
    pub folder_name: String,
    /// Step 2 folder path.
    pub folder_path: String,
    /// Step 2 session count note.
    pub folder_detail: String,
    /// Step 3 subtitle note.
    pub approvals_meta: String,
    /// Step 3 footer note.
    pub approvals_note: String,
    /// Step 3 approval policy cards.
    pub approvals: Vec<ApprovalChoice>,
    /// Footer inline text-size selector value (`Default · 13`).
    pub text_size_value: String,
    /// Primary launch button label (`Open parser`).
    pub open_label: String,
}

/// Model of the `Settings` window (`7.1` and `7.2`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsWindowModel {
    /// Active navigation section.
    pub section: SettingsSection,
    /// Shows an unread dot beside `What's new` in the nav when true.
    pub whats_new_dot: bool,
    /// Selected conversation text size.
    pub text_size: TextSize,
    /// Selected code font size rule (`Same as text`).
    pub code_size_label: String,
    /// Selected theme mode.
    pub mode: ThemeMode,
    /// Selected spacing density.
    pub spacing: Spacing,
    /// Parsed or fixture changelog releases for `What's new`.
    pub releases: Vec<ReleaseEntry>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_sections_list_all_seven_pages_in_order() {
        assert_eq!(SettingsSection::ALL.len(), 7);
        assert_eq!(SettingsSection::ALL[0].label(), "Appearance");
        assert_eq!(SettingsSection::ALL[5].label(), "What's new");
    }
}
