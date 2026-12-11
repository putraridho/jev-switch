//! Putting a page's settings back: what goes back (the zone's line and the dialog's list of
//! changes) and the patch that does it. Only the page's own settings move.

use jev_usage_core::ipc::{HourCycle, Settings, SettingsPatch, Theme};

use super::marks::Marks;
use super::page::Page;

/// One setting the reset changes: its name, its value now, and its default.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Change {
    /// "Warning mark".
    pub what: &'static str,
    /// "85%".
    pub from: String,
    /// "80%".
    pub to: String,
}

/// The pages with a reset zone.
pub fn resettable(page: Page) -> bool {
    matches!(page, Page::Providers | Page::Limits | Page::Appearance | Page::Startup)
}

/// The page's name in "Reset …".
pub fn area(page: Page) -> &'static str {
    match page {
        Page::Providers => "providers",
        Page::Limits => "limits & alerts",
        Page::Appearance => "appearance",
        Page::Startup => "startup & tray",
        _ => "",
    }
}

/// The zone's line: what goes back.
pub fn what(page: Page) -> &'static str {
    match page {
        Page::Providers => "Shows every provider again and turns the live check off.",
        Page::Limits => "Warning back to 80%, critical to 95%, and every notification on.",
        Page::Appearance => "Theme back to System, zoom to 100% and the clock to Auto.",
        Page::Startup => "Start at login and keep running in the tray, both on.",
        _ => "",
    }
}

/// The dialog's last line: what stays as it is.
pub fn untouched(page: Page) -> &'static str {
    match page {
        Page::Providers => "Limits, appearance and workspace settings aren't touched.",
        Page::Limits => "Providers, appearance and workspace settings aren't touched.",
        Page::Appearance => "Providers, limits and workspace settings aren't touched.",
        _ => "Providers, limits, appearance and workspace settings aren't touched.",
    }
}

/// The patch that puts `page` back.
pub fn patch(page: Page) -> SettingsPatch {
    let d = Settings::defaults();
    let none = SettingsPatch::default();
    match page {
        Page::Providers => SettingsPatch { hidden_providers: Some(Vec::new()), claude_live_check: Some(d.claude_live_check), ..none },
        Page::Limits => SettingsPatch {
            warn_bp: Some(d.warn_bp),
            critical_bp: Some(d.critical_bp),
            notifications: Some(d.notifications),
            notify_warn: Some(d.notify_warn),
            notify_critical: Some(d.notify_critical),
            notify_chat_waiting: Some(d.notify_chat_waiting),
            notify_agent_finished: Some(d.notify_agent_finished),
            ..none
        },
        Page::Appearance => SettingsPatch { theme: Some(d.theme), zoom_pct: Some(d.zoom_pct), hour_cycle: Some(d.hour_cycle), ..none },
        Page::Startup => SettingsPatch { autostart: Some(d.autostart), close_to_tray: Some(d.close_to_tray), ..none },
        _ => none,
    }
}

fn on(b: bool) -> String {
    if b { "On" } else { "Off" }.to_owned()
}

/// The theme's name.
pub fn theme_name(theme: Theme) -> &'static str {
    match theme {
        Theme::System => "System",
        Theme::Light => "Light",
        Theme::Dark => "Dark",
    }
}

/// The clock's name.
pub fn clock_name(hour: HourCycle) -> &'static str {
    match hour {
        HourCycle::Auto => "Auto",
        HourCycle::H12 => "12-hour",
        HourCycle::H24 => "24-hour",
    }
}

/// What resetting `page` would change from `now`; empty when it is already at its defaults.
pub fn changes(page: Page, now: &Settings) -> Vec<Change> {
    let d = Settings::defaults();
    let mut list = Vec::new();
    let mut add = |what: &'static str, from: String, to: String| {
        if from != to {
            list.push(Change { what, from, to });
        }
    };
    match page {
        Page::Providers => {
            add("Hidden providers", now.hidden_providers.len().to_string(), "0".to_owned());
            add("Claude live check", on(now.claude_live_check), on(d.claude_live_check));
        }
        Page::Limits => {
            let (m, dm) = (Marks::of(now.warn_bp, now.critical_bp), Marks::of(d.warn_bp, d.critical_bp));
            add("Warning mark", format!("{}%", m.warn), format!("{}%", dm.warn));
            add("Critical mark", format!("{}%", m.critical), format!("{}%", dm.critical));
            add("Notifications", on(now.notifications), on(d.notifications));
            add("Warning alert", on(now.notify_warn), on(d.notify_warn));
            add("Critical alert", on(now.notify_critical), on(d.notify_critical));
            add("Agent waiting alert", on(now.notify_chat_waiting), on(d.notify_chat_waiting));
            add("Agent finished alert", on(now.notify_agent_finished), on(d.notify_agent_finished));
        }
        Page::Appearance => {
            add("Theme", theme_name(now.theme).to_owned(), theme_name(d.theme).to_owned());
            add("Zoom", format!("{}%", now.zoom_pct), format!("{}%", d.zoom_pct));
            add("Clock", clock_name(now.hour_cycle).to_owned(), clock_name(d.hour_cycle).to_owned());
        }
        Page::Startup => {
            add("Start at login", on(now.autostart), on(d.autostart));
            add("Keep running in the tray", on(now.close_to_tray), on(d.close_to_tray));
        }
        _ => {}
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reset_lists_only_what_moves_and_patches_only_its_page() {
        let mut now = Settings::defaults();
        now.warn_bp = 8_500;
        now.critical_bp = 9_700;
        now.notify_chat_waiting = false;
        now.zoom_pct = 150;
        let list = changes(Page::Limits, &now);
        let names: Vec<_> = list.iter().map(|c| (c.what, c.from.as_str(), c.to.as_str())).collect();
        assert_eq!(names, [("Warning mark", "85%", "80%"), ("Critical mark", "97%", "95%"), ("Agent waiting alert", "Off", "On")]);
        let reset = now.apply(patch(Page::Limits)).unwrap();
        assert_eq!((reset.warn_bp, reset.critical_bp, reset.notify_chat_waiting, reset.zoom_pct), (8_000, 9_500, true, 150));
        assert!(changes(Page::Startup, &Settings::defaults()).is_empty());
    }
}
