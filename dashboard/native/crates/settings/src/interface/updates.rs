//! About's Updates and History rows: the check and the install run off the UI thread, the
//! automatic check follows the setting once after the app starts, and the History row's size is
//! read when the page opens.

use std::sync::Arc;
use std::time::Duration;

use gpui::{div, prelude::*, Context, IntoElement};
use waffle::px;
use waffle::button::{small_button, Look};
use waffle::theme::face;
use waffle::Waffle;

use super::parts::status;
use super::screen::SettingsScreen;
use crate::application::updates::{HistorySize, Storage, Updates};
use crate::domain::status::Health;
use crate::domain::updates::{self as words, Act, Phase, Tone};

/// How long after the app starts the automatic check waits, so it never competes with the
/// first readings.
const AUTO_CHECK_AFTER: Duration = Duration::from_secs(15);

/// The update and the history, as About shows them.
pub struct About {
    updates: Arc<dyn Updates>,
    storage: Arc<dyn Storage>,
    /// Where the update stands.
    pub(super) phase: Phase,
    /// The history's size, once read.
    history: Option<HistorySize>,
}

impl About {
    /// About over `updates` and `storage`; a check that ended before (the design's samples) is
    /// remembered.
    pub fn new(updates: Arc<dyn Updates>, storage: Arc<dyn Storage>) -> Self {
        let phase = updates.checked().map_or(Phase::Idle, |at_ms| Phase::UpToDate { at_ms });
        Self { updates, storage, phase, history: None }
    }
}

impl SettingsScreen {
    /// Reads the history's size off the UI thread.
    pub(super) fn load_history(&mut self, cx: &mut Context<Self>) {
        let storage = Arc::clone(&self.about.storage);
        let read = cx.background_spawn(async move { storage.history() });
        cx.spawn(async move |this, cx| {
            let size = read.await;
            let _ = this.update(cx, |screen, cx| {
                screen.about.history = size;
                cx.notify();
            });
        })
        .detach();
    }

    /// The automatic check: once, a little after the app starts, when "Check for updates
    /// automatically" is on. It says only that a release is there; nothing is installed.
    pub(super) fn auto_check(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(AUTO_CHECK_AFTER).await;
            let Ok(wanted) = this.update(cx, |screen, _| screen.current().auto_update) else { return };
            if wanted {
                let _ = this.update(cx, |screen, cx| screen.check_now(true, cx));
            }
        })
        .detach();
    }

    /// Asks for a newer release. A quiet check (the automatic one) shows nothing unless a
    /// release is found.
    pub(super) fn check_now(&mut self, quiet: bool, cx: &mut Context<Self>) {
        if self.about.phase.busy() {
            return;
        }
        let before = std::mem::replace(&mut self.about.phase, if quiet { Phase::Idle } else { Phase::Checking });
        cx.notify();
        let updates = Arc::clone(&self.about.updates);
        let asked = cx.background_spawn(async move { updates.check() });
        cx.spawn(async move |this, cx| {
            let answer = asked.await;
            let _ = this.update(cx, |screen, cx| {
                let at_ms = screen.time.now().0;
                screen.about.phase = match answer {
                    Ok(found) => match Phase::found(found, at_ms) {
                        Phase::UpToDate { .. } if quiet => before,
                        phase => phase,
                    },
                    Err(_) if quiet => before,
                    Err(_) => Phase::Failed,
                };
                cx.notify();
            });
        })
        .detach();
    }

    /// Installs the release that was found.
    fn install_now(&mut self, cx: &mut Context<Self>) {
        let Phase::Available { version, can_install: true } = self.about.phase.clone() else { return };
        self.about.phase = Phase::Installing { version };
        cx.notify();
        let updates = Arc::clone(&self.about.updates);
        let done = cx.background_spawn(async move { updates.install() });
        cx.spawn(async move |this, cx| {
            let answer = done.await;
            let _ = this.update(cx, |screen, cx| {
                screen.about.phase = match answer {
                    Ok(installed) if screen.about.phase.busy() => Phase::installed(installed),
                    _ => Phase::Failed,
                };
                cx.notify();
            });
        })
        .detach();
    }

    /// "today 9:12 AM", or the date and time on another day: when the last check ended.
    pub(super) fn checked_words(&self, at_ms: u64) -> String {
        let (clock, _) = self.clock();
        clock.moment(at_ms / 1_000)
    }

    /// The sentence under "Updates".
    pub(super) fn updates_help(&self, t: &Waffle) -> gpui::AnyElement {
        let checked = match self.about.phase {
            Phase::UpToDate { at_ms } => self.checked_words(at_ms),
            _ => String::new(),
        };
        let line = self.about.phase.line(&checked);
        match line.tone {
            Tone::Plain => div().child(line.text).into_any_element(),
            Tone::Good => status(Health::Ok, line.text, t).into_any_element(),
            Tone::Bad => status(Health::Failed, line.text, t).into_any_element(),
        }
    }

    /// "Check now" or "Install 0.6.0".
    pub(super) fn updates_button(&self, t: &Waffle, cx: &mut Context<Self>) -> gpui::AnyElement {
        let button = self.about.phase.button();
        let mut control = small_button("entry-updates", &button.label, Look::Outline, t);
        if button.enabled {
            let act = button.act;
            control = control.on_click(cx.listener(move |screen, _, _, cx| match act {
                Act::Check => screen.check_now(false, cx),
                Act::Install => screen.install_now(cx),
            }));
        }
        control.into_any_element()
    }

    /// The History row's size.
    pub(super) fn history_text(&self, t: &Waffle) -> gpui::AnyElement {
        let text = self.about.history.map_or_else(|| "…".to_owned(), words::history);
        div().text_size(px(13.0)).text_color(t.muted).font_family(face::SANS).text_right().child(text).into_any_element()
    }
}
