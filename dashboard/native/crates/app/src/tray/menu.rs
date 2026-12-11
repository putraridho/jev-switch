//! The tray menu as plain values (DESIGN 9.11, "Tray, close-to-tray and notifications" ·
//! 1): a row per provider window from `core::text::tray_rows`, the chat's wait, then the
//! app's rows. Everything is in the menu because Linux hosts deliver menus, not clicks. Pure:
//! the native adapter only lays these entries out.

use jev_usage_core::ipc::{ProviderKey, Settings, Snapshot};
use jev_usage_core::text::{tray_rows, LocalTime, TrayRow};
use jev_usage_core::time::UnixSeconds;

/// What a menu row does.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum TrayAction {
    /// A provider row: opens that provider.
    Provider(ProviderKey),
    /// "◆ … waiting for you": opens the next agent waiting in the peek.
    ChatWaiting,
    /// "Open dashboard": the window on its last view.
    OpenDashboard,
    /// "Open chat".
    OpenChat,
    /// "Refresh now".
    Refresh,
    /// The Notifications checkbox.
    ToggleNotifications,
    /// "Quit Flashboard".
    Quit,
}

const PROVIDER_PREFIX: &str = "provider:";

impl TrayAction {
    /// The menu item's id.
    pub fn id(self) -> String {
        match self {
            Self::Provider(p) => format!("{PROVIDER_PREFIX}{}", ProviderKey::ALL.iter().position(|k| *k == p).unwrap_or(0)),
            Self::ChatWaiting => "chat-waiting".into(),
            Self::OpenDashboard => "open-dashboard".into(),
            Self::OpenChat => "open-chat".into(),
            Self::Refresh => "refresh".into(),
            Self::ToggleNotifications => "notifications".into(),
            Self::Quit => "quit".into(),
        }
    }

    /// The action of a menu item id; `None` for an id the tray did not make.
    pub fn parse(id: &str) -> Option<Self> {
        if let Some(slot) = id.strip_prefix(PROVIDER_PREFIX) {
            return ProviderKey::ALL.get(slot.parse::<usize>().ok()?).copied().map(Self::Provider);
        }
        Some(match id {
            "chat-waiting" => Self::ChatWaiting,
            "open-dashboard" => Self::OpenDashboard,
            "open-chat" => Self::OpenChat,
            "refresh" => Self::Refresh,
            "notifications" => Self::ToggleNotifications,
            "quit" => Self::Quit,
            _ => return None,
        })
    }
}

/// Everything the menu shows. The native menu is rebuilt only when this value changes.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct TrayModel {
    /// The provider rows.
    pub rows: Vec<TrayRow>,
    /// The Notifications checkbox.
    pub notifications: bool,
    /// "Codex is waiting for you", "3 agents are waiting for you" while agents wait on the
    /// person.
    pub chat_waiting: Option<String>,
}

/// The menu for the service's `snapshot` (none before its first) and `settings`, at `now`.
pub fn model(
    snapshot: Option<&Snapshot>,
    settings: &Settings,
    now: UnixSeconds,
    local: &dyn LocalTime,
    chat_waiting: Option<String>,
) -> TrayModel {
    TrayModel {
        rows: snapshot.map(|s| tray_rows(s, now, local, settings.hour_cycle)).unwrap_or_default(),
        notifications: settings.notifications,
        chat_waiting,
    }
}

/// One line of the menu.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Entry {
    /// A row that does `action`. Rows are never greyed: hosts make greyed text unreadable.
    Item {
        /// What it does.
        action: TrayAction,
        /// Its words.
        text: String,
    },
    /// A checkbox row.
    Check {
        /// What it toggles.
        action: TrayAction,
        /// Its words.
        text: &'static str,
        /// Ticked.
        checked: bool,
    },
    /// A rule between groups.
    Separator,
}

/// The app's rows, after the providers and the chat's wait.
const OPEN_DASHBOARD: &str = "Open dashboard";
const OPEN_CHAT: &str = "Open chat";
const REFRESH: &str = "Refresh now";
const NOTIFICATIONS: &str = "Notifications";
const QUIT: &str = "Quit Flashboard";

/// The menu's lines, top to bottom.
pub fn entries(model: &TrayModel) -> Vec<Entry> {
    let item = |action, text: &str| Entry::Item { action, text: text.to_owned() };
    let mut out: Vec<Entry> = model.rows.iter().map(|row| item(TrayAction::Provider(row.provider), &row.text)).collect();
    if !out.is_empty() {
        out.push(Entry::Separator);
    }
    if let Some(waiting) = &model.chat_waiting {
        out.push(item(TrayAction::ChatWaiting, &format!("◆ {waiting}")));
        out.push(Entry::Separator);
    }
    out.extend([
        item(TrayAction::OpenDashboard, OPEN_DASHBOARD),
        item(TrayAction::OpenChat, OPEN_CHAT),
        item(TrayAction::Refresh, REFRESH),
        Entry::Check { action: TrayAction::ToggleNotifications, text: NOTIFICATIONS, checked: model.notifications },
        Entry::Separator,
        item(TrayAction::Quit, QUIT),
    ]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use jev_usage_core::text::LocalStamp;

    struct Utc;
    impl LocalTime for Utc {
        fn local(&self, at: UnixSeconds) -> LocalStamp {
            LocalStamp { year: 2026, month: 12, day: 14, hour: u8::try_from(at.0 / 3600 % 24).unwrap_or(0), minute: 0, weekday: 0 }
        }
    }

    #[test]
    fn every_action_round_trips_through_its_menu_id() {
        let mut all = vec![
            TrayAction::ChatWaiting,
            TrayAction::OpenDashboard,
            TrayAction::OpenChat,
            TrayAction::Refresh,
            TrayAction::ToggleNotifications,
            TrayAction::Quit,
        ];
        all.extend(ProviderKey::ALL.iter().copied().map(TrayAction::Provider));
        for action in all {
            assert_eq!(TrayAction::parse(&action.id()), Some(action), "{action:?}");
        }
        assert_eq!(TrayAction::parse("provider:99"), None);
        assert_eq!(TrayAction::parse("something"), None);
    }

    #[test]
    fn before_the_first_snapshot_the_menu_has_only_the_apps_rows() {
        let m = model(None, &Settings::defaults(), UnixSeconds(0), &Utc, None);
        let lines = entries(&m);
        assert_eq!(lines.len(), 6);
        assert_eq!(lines[0], Entry::Item { action: TrayAction::OpenDashboard, text: OPEN_DASHBOARD.into() });
        assert_eq!(lines[3], Entry::Check { action: TrayAction::ToggleNotifications, text: NOTIFICATIONS, checked: true });
        assert_eq!(lines[5], Entry::Item { action: TrayAction::Quit, text: QUIT.into() });
    }

    #[test]
    fn the_chats_wait_gets_its_own_group_and_the_checkbox_follows_the_setting() {
        let mut settings = Settings::defaults();
        settings.notifications = false;
        let m = model(None, &settings, UnixSeconds(0), &Utc, Some("3 agents are waiting for you".into()));
        let lines = entries(&m);
        assert_eq!(lines[0], Entry::Item { action: TrayAction::ChatWaiting, text: "◆ 3 agents are waiting for you".into() });
        assert_eq!(lines[1], Entry::Separator);
        assert!(lines.contains(&Entry::Check { action: TrayAction::ToggleNotifications, text: NOTIFICATIONS, checked: false }));
    }

    #[test]
    fn provider_rows_come_first_then_a_rule() {
        let m = TrayModel {
            rows: vec![TrayRow { provider: ProviderKey::Codex, text: "Codex · 5-hour 31% · resets 17:40".into() }],
            notifications: true,
            chat_waiting: None,
        };
        let lines = entries(&m);
        assert_eq!(lines[0], Entry::Item { action: TrayAction::Provider(ProviderKey::Codex), text: "Codex · 5-hour 31% · resets 17:40".into() });
        assert_eq!(lines[1], Entry::Separator);
    }
}
