//! One row per setting ([`Entry`]), drawn the same on its page and in search results: the
//! label and help (with the query marked), and the live control.

use std::rc::Rc;

use gpui::{div, prelude::*, Context, HighlightStyle, SharedString, StyledText};
use waffle::px;
use jev_usage_core::ipc::{SettingsPatch, Theme};
use waffle::button::{small_button, Look};
use waffle::seg::{seg, Choose, SegLook};
use waffle::switch::switch;
use waffle::theme::face;
use waffle::Waffle;

use super::parts::{status, Row};
use super::screen::{Confirm, SettingsScreen};
use crate::domain::appearance::{chosen, clock_example, CLOCKS, THEMES, ZOOMS, ZOOM_LABELS};
use crate::domain::layout::Layout;
use crate::domain::marks::Marks;
use crate::domain::phone::{network_name, NETWORKS};
use jev_usage_core::settings::PhoneNetwork;
use crate::domain::reset::{clock_name, theme_name};
use crate::domain::search::{find, Entry, Facts};
use crate::domain::status::Health;

/// `text` with the first match of `query` on the mark colour.
pub fn marked(text: &'static str, query: &str, t: &Waffle) -> StyledText {
    let styled = StyledText::new(SharedString::from(text));
    match find(text, query) {
        Some(range) => styled.with_highlights([(range, HighlightStyle { background_color: Some(t.mark), color: Some(t.ink), ..HighlightStyle::default() })]),
        None => styled,
    }
}

/// A switch's patch for each switched entry.
fn flip(entry: Entry, on: bool) -> SettingsPatch {
    let none = SettingsPatch::default();
    match entry {
        Entry::Notifications => SettingsPatch { notifications: Some(on), ..none },
        Entry::NotifyWarn => SettingsPatch { notify_warn: Some(on), ..none },
        Entry::NotifyCritical => SettingsPatch { notify_critical: Some(on), ..none },
        Entry::NotifyChat => SettingsPatch { notify_chat_waiting: Some(on), ..none },
        Entry::NotifyFinished => SettingsPatch { notify_agent_finished: Some(on), ..none },
        Entry::Autostart => SettingsPatch { autostart: Some(on), ..none },
        Entry::CloseToTray => SettingsPatch { close_to_tray: Some(on), ..none },
        Entry::SingleKeys => SettingsPatch { shortcuts: Some(on), ..none },
        Entry::AutoUpdate => SettingsPatch { auto_update: Some(on), ..none },
        Entry::PhoneAnswers => SettingsPatch { phone_answers: Some(on), ..none },
        _ => none,
    }
}

impl SettingsScreen {
    /// The facts the rows' words depend on.
    pub(super) fn facts<'a>(&self, settings: &'a jev_usage_core::ipc::Settings) -> Facts<'a> {
        Facts { settings, tray: self.system.tray() }
    }

    /// A segmented control that saves `set(list[i])` when segment `i` is chosen.
    pub(super) fn chooser<T: Copy + 'static>(&self, list: &'static [T], set: fn(T) -> SettingsPatch, cx: &mut Context<Self>) -> Choose {
        let this = cx.entity().downgrade();
        Rc::new(move |index, _, cx| {
            if let Some(value) = list.get(index).copied() {
                this.update(cx, |screen, cx| screen.save(set(value), cx)).ok();
            }
        })
    }

    fn toggle(&self, entry: Entry, on: bool, enabled: bool, t: &Waffle, cx: &mut Context<Self>) -> gpui::AnyElement {
        let id = SharedString::from(format!("entry-{entry:?}"));
        switch(id, on, t).when(enabled, |s| s.on_click(self.saver(move |_| flip(entry, !on), cx))).into_any_element()
    }

    /// `entry`'s row, the query marked; the caller adds `last`, `indent` and the like.
    pub(super) fn entry_row(&self, entry: Entry, query: &str, l: &Layout, t: &Waffle, cx: &mut Context<Self>) -> Row {
        let settings = self.current();
        let facts = self.facts(&settings);
        let compact = l.compact();
        let mut row = Row::new(marked(entry.label(), query, t));
        if let Some(help) = entry.help(facts) {
            row = row.help(marked(help, query, t));
        }
        let look = SegLook { full: compact, ..SegLook::default() };
        let control = match entry {
            Entry::LiveCheck => {
                let live = settings.claude_live_check;
                switch("entry-live-check", live, t)
                    .on_click(cx.listener(move |screen, _, _, cx| {
                        if live {
                            screen.save(SettingsPatch { claude_live_check: Some(false), ..SettingsPatch::default() }, cx);
                        } else {
                            screen.ask(Confirm::LiveCheck, cx);
                        }
                    }))
                    .into_any_element()
            }
            Entry::Marks => {
                let m = Marks::of(settings.warn_bp, settings.critical_bp);
                div().font_family(face::MONO).text_size(px(13.0)).child(format!("{}% · {}%", m.warn, m.critical)).into_any_element()
            }
            Entry::Notifications => self.toggle(entry, settings.notifications, true, t, cx),
            Entry::NotifyWarn => self.toggle(entry, settings.notify_warn, true, t, cx),
            Entry::NotifyCritical => self.toggle(entry, settings.notify_critical, true, t, cx),
            Entry::NotifyChat => self.toggle(entry, settings.notify_chat_waiting, true, t, cx),
            Entry::NotifyFinished => self.toggle(entry, settings.notify_agent_finished, true, t, cx),
            Entry::Autostart => self.toggle(entry, settings.autostart, true, t, cx),
            Entry::CloseToTray => {
                let tray = facts.tray.unwrap_or(true);
                self.toggle(entry, settings.close_to_tray && tray, tray, t, cx)
            }
            Entry::SingleKeys => self.toggle(entry, settings.shortcuts, true, t, cx),
            Entry::AutoUpdate => self.toggle(entry, settings.auto_update, true, t, cx),
            Entry::PhoneAnswers => self.toggle(entry, settings.phone_answers, true, t, cx),
            Entry::PhoneNetwork => {
                let names = NETWORKS.map(network_name);
                let set: fn(PhoneNetwork) -> SettingsPatch = |network| SettingsPatch { phone_network: Some(network), ..SettingsPatch::default() };
                seg("entry-phone-network", &names, chosen(&NETWORKS, &settings.phone_network), look, self.chooser(&NETWORKS, set, cx), t).into_any_element()
            }
            Entry::Updates => {
                row = row.help(self.updates_help(t));
                self.updates_button(t, cx)
            }
            Entry::History => self.history_text(t),
            Entry::Theme => {
                let names = THEMES.map(theme_name);
                let set: fn(Theme) -> SettingsPatch = |theme| SettingsPatch { theme: Some(theme), ..SettingsPatch::default() };
                seg("entry-theme", &names, chosen(&THEMES, &settings.theme), look, self.chooser(&THEMES, set, cx), t).into_any_element()
            }
            Entry::Zoom => seg(
                "zoom",
                &ZOOM_LABELS,
                chosen(&ZOOMS, &settings.zoom_pct),
                SegLook { mono: true, ..look },
                self.chooser(&ZOOMS, |z| SettingsPatch { zoom_pct: Some(z), ..SettingsPatch::default() }, cx),
                t,
            )
            .into_any_element(),
            Entry::Clock => {
                row = row.help(
                    div()
                        .flex()
                        .flex_wrap()
                        .child("Resets read ")
                        .child(div().font_family(face::MONO).text_color(t.ink).child(clock_example(settings.hour_cycle)))
                        .child(format!(" with {} here.", clock_name(settings.hour_cycle))),
                );
                let clocks = CLOCKS.map(clock_name);
                seg("clock", &clocks, chosen(&CLOCKS, &settings.hour_cycle), look, self.chooser(&CLOCKS, |h| SettingsPatch { hour_cycle: Some(h), ..SettingsPatch::default() }, cx), t)
                    .into_any_element()
            }
            Entry::Version => div().font_family(face::MONO).text_size(px(13.0)).child(self.system.version()).into_any_element(),
            Entry::Sources => {
                let actions = Rc::clone(&self.actions);
                small_button("entry-sources", "↻ Refresh", Look::Outline, t).on_click(move |_, _, _| actions.refresh_all()).into_any_element()
            }
            Entry::Tray => match facts.tray {
                Some(true) => status(Health::Ok, "Available", t),
                Some(false) => status(Health::Off, "Not available", t),
                None => status(Health::Unknown, "Can't tell", t),
            }
            .into_any_element(),
        };
        let stack = compact && matches!(entry, Entry::Theme | Entry::Zoom | Entry::Clock | Entry::PhoneNetwork);
        row.control(control).stack(stack).dim(entry == Entry::CloseToTray && facts.tray == Some(false))
    }
}
