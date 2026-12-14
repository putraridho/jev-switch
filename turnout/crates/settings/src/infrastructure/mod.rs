//! Exact design fixtures and live `CHANGELOG.md` loader for Turnout's first-run and Settings screens.

use turnout_kit::{Spacing, TextSize, ThemeMode};

use crate::application::parse_changelog_releases;
use crate::domain::{
    ApprovalChoice, FirstRunModel, ReleaseEntry, SettingsSection, SettingsWindowModel, SetupModelRow,
};

const REPO_CHANGELOG: &str = include_str!("../../../../../CHANGELOG.md");

/// Fixture for screen `1.1 · First run`.
pub fn first_run_fixture() -> FirstRunModel {
    FirstRunModel {
        window_title: "Turnout".into(),
        intro_title: "Welcome to Turnout".into(),
        intro_text: "jev-code in a window. It uses the same sessions, sign-ins and settings as jev-code in your terminal, so most of this is already filled in.".into(),
        models_meta: "Found 2 sign-ins from jev-code".into(),
        models_note: "You can add the rest later. Work goes to whichever model you've signed in to.".into(),
        models: vec![
            SetupModelRow { label: "Claude".into(), detail: "Max 5x · from jev-code".into(), connected: true, action: None },
            SetupModelRow { label: "Codex".into(), detail: "Plus · from jev-code".into(), connected: true, action: None },
            SetupModelRow { label: "Antigravity".into(), detail: String::new(), connected: false, action: Some("Sign in".into()) },
            SetupModelRow { label: "DeepSeek".into(), detail: String::new(), connected: false, action: Some("Add key".into()) },
        ],
        folder_name: "parser".into(),
        folder_path: "~/proj/parser".into(),
        folder_detail: "6 sessions from the terminal".into(),
        approvals_meta: "Same choice as jev-code".into(),
        approvals_note: "Questions from the AI always wait for you, whichever you pick.".into(),
        approvals: vec![
            ApprovalChoice { label: "Ask every time".into(), hint: "Even for reading files".into(), selected: false },
            ApprovalChoice { label: "Ask before changes".into(), hint: "Reads freely, asks before editing or running".into(), selected: true },
            ApprovalChoice { label: "Ask only for risky ones".into(), hint: "Deletes, pushes, installs".into(), selected: false },
        ],
        text_size_value: "Default · 13".into(),
        open_label: "Open parser".into(),
    }
}

/// Fixture for screen `7.1 · Settings · Appearance`.
pub fn appearance_fixture() -> SettingsWindowModel {
    SettingsWindowModel {
        section: SettingsSection::Appearance,
        whats_new_dot: true,
        text_size: TextSize::Default,
        code_size_label: "Same as text".into(),
        mode: ThemeMode::Dark,
        spacing: Spacing::Comfortable,
        releases: live_changelog_releases(),
    }
}

/// Fixture for screen `7.2 · Settings · What's new`.
pub fn whats_new_fixture() -> SettingsWindowModel {
    SettingsWindowModel {
        section: SettingsSection::WhatsNew,
        whats_new_dot: false,
        text_size: TextSize::Default,
        code_size_label: "Same as text".into(),
        mode: ThemeMode::Dark,
        spacing: Spacing::Comfortable,
        releases: vec![
            ReleaseEntry {
                version: "1.51.1".into(),
                meta: "You're on this one".into(),
                lines: vec!["Pasting works on macOS, and takes JPEG, WebP and GIF images as well as PNG.".into()],
            },
            ReleaseEntry {
                version: "1.51.0".into(),
                meta: String::new(),
                lines: vec![
                    "Each conversation sees only its own workers.".into(),
                    "Antigravity shows its thinking and every diff, and can lead a team.".into(),
                    "A turn with images never goes to DeepSeek V4 Pro.".into(),
                ],
            },
            ReleaseEntry {
                version: "1.50.0".into(),
                meta: String::new(),
                lines: vec!["GPT-6.3 Astra joins the routing, and Codex can work for hours.".into()],
            },
        ],
    }
}

/// Parses the latest three releases from the repository's `CHANGELOG.md` for live mode.
pub fn live_changelog_releases() -> Vec<ReleaseEntry> {
    parse_changelog_releases(REPO_CHANGELOG, "1.52.1", 3)
}
