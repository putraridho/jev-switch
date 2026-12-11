//! Search: every setting a row shows, by name and description, so a query finds it and the
//! results page can draw the same row; the matching and the highlight are here, pure.

use std::ops::Range;

use jev_usage_core::ipc::Settings;

use super::keys::single_help;
use super::page::Page;
use super::updates;

/// A setting that has a row of its own.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Entry {
    /// Providers: asking Claude directly.
    LiveCheck,
    /// Limits: where meters turn.
    Marks,
    /// Limits: notifications at all.
    Notifications,
    /// Limits: past the warning mark.
    NotifyWarn,
    /// Limits: past the critical mark.
    NotifyCritical,
    /// Limits: an agent waiting on the person.
    NotifyChat,
    /// Limits: an agent finishing or stopping.
    NotifyFinished,
    /// Appearance: light, dark or the system's.
    Theme,
    /// Appearance: zoom.
    Zoom,
    /// Appearance: 12- or 24-hour.
    Clock,
    /// Startup: start at login.
    Autostart,
    /// Startup: keep running in the tray.
    CloseToTray,
    /// Keyboard: single-key shortcuts.
    SingleKeys,
    /// Phone: a paired phone may answer agents.
    PhoneAnswers,
    /// Phone: Tailscale, Wi-Fi or both.
    PhoneNetwork,
    /// Diagnostics: the version.
    Version,
    /// Diagnostics: looking for a newer release.
    Updates,
    /// Diagnostics: looking for one on its own after startup.
    AutoUpdate,
    /// Diagnostics: the history's size.
    History,
    /// Diagnostics: where the numbers come from.
    Sources,
    /// Diagnostics: whether there is a tray.
    Tray,
}

/// What a row's words depend on.
#[derive(Clone, Copy, Debug)]
pub struct Facts<'a> {
    /// The settings now.
    pub settings: &'a Settings,
    /// Whether this desktop has a tray (`None`: can't tell).
    pub tray: Option<bool>,
}

impl Entry {
    /// Every entry, in page order.
    pub const ALL: [Self; 21] = [
        Self::LiveCheck,
        Self::Marks,
        Self::Notifications,
        Self::NotifyWarn,
        Self::NotifyCritical,
        Self::NotifyChat,
        Self::NotifyFinished,
        Self::Theme,
        Self::Zoom,
        Self::Clock,
        Self::Autostart,
        Self::CloseToTray,
        Self::SingleKeys,
        Self::PhoneAnswers,
        Self::PhoneNetwork,
        Self::Version,
        Self::Updates,
        Self::AutoUpdate,
        Self::History,
        Self::Sources,
        Self::Tray,
    ];

    /// Its page.
    pub fn page(self) -> Page {
        match self {
            Self::LiveCheck => Page::Providers,
            Self::Marks | Self::Notifications | Self::NotifyWarn | Self::NotifyCritical | Self::NotifyChat | Self::NotifyFinished => Page::Limits,
            Self::Theme | Self::Zoom | Self::Clock => Page::Appearance,
            Self::Autostart | Self::CloseToTray => Page::Startup,
            Self::SingleKeys => Page::Keyboard,
            Self::PhoneAnswers | Self::PhoneNetwork => Page::Phone,
            Self::Version | Self::Updates | Self::AutoUpdate | Self::History | Self::Sources | Self::Tray => Page::Diagnostics,
        }
    }

    /// Its row's label.
    pub fn label(self) -> &'static str {
        match self {
            Self::LiveCheck => "Check Claude live",
            Self::Marks => "Warning and critical marks",
            Self::Notifications => "Send notifications",
            Self::NotifyWarn => "When a provider passes the warning mark",
            Self::NotifyCritical => "When a provider passes the critical mark",
            Self::NotifyChat => "When an agent waits for me",
            Self::NotifyFinished => "When an agent finishes or stops",
            Self::Theme => "Theme",
            Self::Zoom => "Zoom",
            Self::Clock => "Clock",
            Self::Autostart => "Start at login",
            Self::CloseToTray => "Keep running in the tray when the window closes",
            Self::SingleKeys => "Single-key shortcuts",
            Self::PhoneAnswers => super::phone::ANSWERS_LABEL,
            Self::PhoneNetwork => super::phone::NETWORK_LABEL,
            Self::Version => "Version",
            Self::Updates => updates::LABEL,
            Self::AutoUpdate => updates::AUTO_LABEL,
            Self::History => updates::HISTORY_LABEL,
            Self::Sources => "Sources",
            Self::Tray => "Tray",
        }
    }

    /// The line under the label, as things stand; `None` for a row without one.
    pub fn help(self, facts: Facts<'_>) -> Option<&'static str> {
        let tray = facts.tray.unwrap_or(true);
        Some(match self {
            Self::LiveCheck => "Uses one small request per check, so a little of your plan. Flashboard asks before turning it on.",
            Self::Marks => "Where meters change colour. Drag a marker along the rail, or type the number.",
            Self::Notifications if facts.settings.notifications => "The switches below choose which ones.",
            Self::Notifications => "Off: nothing below is sent.",
            Self::NotifyChat => "An approval or a question, from Flashboard or a terminal, only while the window is hidden.",
            Self::NotifyFinished => "Only while the window is hidden.",
            Self::Theme => "System follows your computer; Light and Dark stay put.",
            Self::Zoom => "Ctrl and + or − also works; Ctrl and 0 resets.",
            Self::Autostart => "Opens quietly and waits in the tray.",
            Self::CloseToTray if tray => "Closing the window hides it; quit from the tray menu.",
            Self::CloseToTray => "No tray is available here.",
            Self::SingleKeys => single_help(facts.settings.shortcuts),
            Self::PhoneAnswers => super::phone::ANSWERS_HELP,
            Self::PhoneNetwork => super::phone::network_help(facts.settings.phone_network),
            Self::Updates => updates::IDLE_HELP,
            Self::AutoUpdate => updates::AUTO_HELP,
            Self::History => updates::HISTORY_HELP,
            Self::Sources => "Where each number comes from, and when it was last read.",
            Self::Tray => "Needed to keep running when the window closes.",
            Self::NotifyWarn | Self::NotifyCritical | Self::Clock | Self::Version => return None,
        })
    }
}

/// Where `query` first appears in `text`, ignoring ASCII case; `None` for an empty query.
pub fn find(text: &str, query: &str) -> Option<Range<usize>> {
    let query = query.trim();
    if query.is_empty() || query.len() > text.len() {
        return None;
    }
    (0..=text.len() - query.len())
        .filter(|&i| text.is_char_boundary(i) && text.is_char_boundary(i + query.len()))
        .find(|&i| text.as_bytes()[i..i + query.len()].eq_ignore_ascii_case(query.as_bytes()))
        .map(|i| i..i + query.len())
}

/// The entries `query` finds, grouped by page in nav order.
pub fn results(query: &str, facts: Facts<'_>) -> Vec<(Page, Vec<Entry>)> {
    let mut groups: Vec<(Page, Vec<Entry>)> = Vec::new();
    for entry in Entry::ALL {
        let hit = find(entry.label(), query).is_some() || entry.help(facts).is_some_and(|help| find(help, query).is_some());
        if !hit {
            continue;
        }
        match groups.last_mut() {
            Some((page, list)) if *page == entry.page() => list.push(entry),
            _ => groups.push((entry.page(), vec![entry])),
        }
    }
    groups
}

/// The results page's title: "3 settings match “tray”", or "No results".
pub fn title(count: usize, query: &str) -> String {
    match count {
        0 => "No results".to_owned(),
        1 => format!("1 setting matches “{}”", query.trim()),
        n => format!("{n} settings match “{}”", query.trim()),
    }
}

/// The line beside the title: "in 2 pages · change them right here".
pub fn where_line(pages: usize) -> String {
    match pages {
        1 => "in 1 page · change them right here".to_owned(),
        n => format!("in {n} pages · change them right here"),
    }
}

/// The empty result's title.
pub fn nothing(query: &str) -> String {
    format!("Nothing matches “{}”", query.trim())
}

/// The empty result's explanation.
pub const NOTHING_HELP: &str =
    "Search looks through every setting's name and description. Try “theme”, “tray” or “notifications”.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_finds_rows_by_name_or_description_grouped_by_page() {
        let settings = Settings::defaults();
        let facts = Facts { settings: &settings, tray: Some(true) };
        let found = results("tray", facts);
        let pages: Vec<_> = found.iter().map(|(p, list)| (*p, list.len())).collect();
        assert_eq!(pages, [(Page::Startup, 2), (Page::Diagnostics, 1)]);
        assert_eq!(title(3, "tray "), "3 settings match “tray”");
        assert_eq!(where_line(pages.len()), "in 2 pages · change them right here");
        assert!(results("proxy", facts).is_empty());
        assert_eq!(find("Start at Login", "login"), Some(9..14));
        assert_eq!(find("anything", "  "), None);
    }
}
