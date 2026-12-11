//! The one-line summary under each page on the compact index ("Warning 80%, critical 95%").

use jev_usage_core::ipc::{Settings, Theme};

use super::marks::Marks;
use super::page::Page;
use super::providers::Row;
use super::status::Health;

/// A summary: an optional status mark, then words.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Summary {
    /// The mark before the words.
    pub mark: Option<Health>,
    /// The words.
    pub text: String,
}

impl Summary {
    fn plain(text: impl Into<String>) -> Self {
        Self { mark: None, text: text.into() }
    }
}

/// The summary of `page`; `None` for the pages whose summary comes from elsewhere (the
/// workspace's tools).
pub fn summary(page: Page, settings: &Settings, providers: &[Row], version: &str) -> Option<Summary> {
    let on = |b: bool| if b { "on" } else { "off" };
    Some(match page {
        Page::Providers => match providers.iter().find(|r| r.shown && !matches!(r.health, Health::Ok | Health::None)) {
            Some(row) => Summary { mark: Some(row.health), text: format!("{} {}", row.name, row.status.to_lowercase()) },
            None => Summary::plain(format!("{} shown", providers.iter().filter(|r| r.shown).count())),
        },
        Page::Limits => {
            let marks = Marks::of(settings.warn_bp, settings.critical_bp);
            Summary::plain(format!("Warning {}%, critical {}%", marks.warn, marks.critical))
        }
        Page::Appearance => {
            let theme = match settings.theme {
                Theme::System => "System",
                Theme::Light => "Light",
                Theme::Dark => "Dark",
            };
            Summary::plain(format!("{theme}, {}%", settings.zoom_pct))
        }
        Page::Startup => Summary::plain(format!(
            "{}, tray {}",
            if settings.autostart { "Starts at login" } else { "Doesn't start at login" },
            on(settings.close_to_tray)
        )),
        Page::Keyboard => Summary::plain(format!("Single keys {}", on(settings.shortcuts))),
        Page::Phone => Summary::plain(super::phone::summary(settings)),
        Page::Diagnostics => Summary::plain(format!("Version {version}, up to date")),
        Page::Mcp | Page::Skills | Page::Permissions => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summaries_read_the_settings() {
        let s = Settings::defaults();
        let line = |p| summary(p, &s, &[], "0.5.11").map(|s| s.text);
        assert_eq!(line(Page::Limits).as_deref(), Some("Warning 80%, critical 95%"));
        assert_eq!(line(Page::Appearance).as_deref(), Some("System, 100%"));
        assert_eq!(line(Page::Startup).as_deref(), Some("Starts at login, tray on"));
        assert_eq!(line(Page::Keyboard).as_deref(), Some("Single keys on"));
        assert_eq!(line(Page::Mcp), None);
    }
}
