//! The Settings screen: which page is open, the edits in progress, the confirm dialog, and
//! the frame around the page at each width (nav, picker, or index and drill-in).

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{div, prelude::*, px, AnyElement, App, Context, Div, EventEmitter, FocusHandle, Focusable, SharedString, Window};
use jev_usage_core::ipc::{ProviderKey, Settings, SettingsPatch, Snapshot};
use waffle::button::{button, Look};
use waffle::dialog::{dialog, Dialog};
use waffle::text::serif;
use waffle::{Mode, Waffle};

use flashboard_usage::application::ports::{Time, UsageActions, UsageFeed, UsageSettings};
use flashboard_usage::domain::copy::Clock;

use super::parts::saved;
use crate::application::ports::{SettingsPorts, System};
use crate::domain::layout::{Layout, CONTENT_MAX, NAV_GAP};
use crate::domain::page::Page;
use crate::domain::providers::{self, Row};

/// How long "Saved" stays after a change.
const SAVED_FOR: Duration = Duration::from_secs(3);

/// What the screen asks the app to do.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SettingsEvent {
    /// Open that provider's page on Usage ("Details ›").
    OpenProvider(ProviderKey),
}

/// A question waiting for the user's answer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Confirm {
    /// Turning on the Claude live check (it spends a little of the plan).
    LiveCheck,
    /// Putting a page's settings back.
    Reset(Page),
}

/// The Settings screen.
pub struct SettingsScreen {
    pub(super) feed: Box<dyn UsageFeed>,
    pub(super) settings: Rc<dyn UsageSettings>,
    pub(super) actions: Rc<dyn UsageActions>,
    pub(super) time: Box<dyn Time>,
    pub(super) system: Box<dyn System>,
    pub(super) mode: Option<Mode>,
    /// The page open (at compact, the one drilled into when `drilled`).
    pub(super) page: Page,
    /// Compact: a page is open over the index.
    pub(super) drilled: bool,
    /// Medium: the page picker's menu is open.
    pub(super) picker_open: bool,
    /// The question on screen.
    pub(super) confirm: Option<Confirm>,
    /// When a change was last saved, for "Saved".
    pub(super) saved_at: Option<Instant>,
    /// A change the service refused.
    pub(super) problem: Option<&'static str>,
    /// The marks being edited on Limits & alerts.
    pub(super) marks: super::limits::MarksEdit,
    focus: FocusHandle,
    /// The search field.
    pub(super) search: super::search::Search,
}

impl Focusable for SettingsScreen {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl EventEmitter<SettingsEvent> for SettingsScreen {}

impl SettingsScreen {
    /// A screen over `ports`, opening on `page`.
    pub fn new(ports: SettingsPorts, page: Page, mode: Option<Mode>, cx: &mut Context<Self>) -> Self {
        let SettingsPorts { feed, settings, actions, time, system } = ports;
        let changes = feed.changed();
        cx.spawn(async move |this, cx| {
            let mut next = changes;
            while next.await {
                let Ok(fresh) = this.update(cx, |screen, cx| {
                    cx.notify();
                    screen.feed.changed()
                }) else {
                    break;
                };
                next = fresh;
            }
        })
        .detach();
        Self {
            feed,
            settings,
            actions,
            time,
            system,
            mode,
            page,
            drilled: true,
            picker_open: false,
            confirm: None,
            saved_at: None,
            problem: None,
            marks: super::limits::MarksEdit::new(cx),
            focus: cx.focus_handle(),
            search: super::search::Search::new(cx),
        }
    }

    /// Opens `page` (at compact, drilled into).
    pub fn open(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
        self.drilled = true;
        self.picker_open = false;
        self.marks.leave();
        cx.notify();
    }

    /// Compact: back to the index of pages.
    pub fn show_index(&mut self, cx: &mut Context<Self>) {
        self.drilled = false;
        cx.notify();
    }

    /// Escape: closes the dialog, then the picker, then (compact) goes back to the index.
    pub fn back(&mut self, cx: &mut Context<Self>) -> bool {
        let handled = if self.confirm.take().is_some() || std::mem::take(&mut self.picker_open) {
            true
        } else if self.drilled {
            self.drilled = false;
            true
        } else {
            false
        };
        cx.notify();
        handled
    }

    pub(super) fn current(&self) -> Settings {
        self.feed.settings()
    }

    pub(super) fn clock(&self) -> (Clock<'_>, Settings) {
        let settings = self.feed.settings();
        (Clock { now: self.time.now(), local: self.time.local(), hour: settings.hour_cycle }, settings)
    }

    pub(super) fn provider_rows(&self) -> Vec<Row> {
        let (clock, settings) = self.clock();
        let snapshot = self.feed.snapshot().unwrap_or(Snapshot { generated_at: 0, providers: Vec::new(), headline: None });
        providers::rows(&snapshot, &settings.hidden_providers, &clock)
    }

    /// Saves `patch`; "Saved" shows once the service has it, a sentence if it refused.
    pub(super) fn save(&mut self, patch: SettingsPatch, cx: &mut Context<Self>) {
        let answer = self.settings.update(patch);
        cx.spawn(async move |this, cx| {
            let saved = answer.await.is_ok();
            let _ = this.update(cx, |screen, cx| {
                screen.problem = (!saved).then_some("Couldn't save that change. Try again.");
                screen.saved_at = saved.then(Instant::now);
                cx.notify();
            });
            if saved {
                cx.background_executor().timer(SAVED_FOR).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            }
        })
        .detach();
    }

    pub(super) fn just_saved(&self) -> bool {
        self.saved_at.is_some_and(|at| at.elapsed() < SAVED_FOR)
    }

    /// A listener that saves the patch `make` builds from the current settings.
    pub(super) fn saver<F: Fn(&Settings) -> SettingsPatch + 'static>(
        &self,
        make: F,
        cx: &mut Context<Self>,
    ) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static + use<F> {
        let this = cx.entity().downgrade();
        move |_, _, cx| {
            this.update(cx, |screen, cx| {
                let patch = make(&screen.current());
                screen.save(patch, cx);
            })
            .ok();
        }
    }

    pub(super) fn ask(&mut self, confirm: Confirm, cx: &mut Context<Self>) {
        self.confirm = Some(confirm);
        cx.notify();
    }

    fn answer(&mut self, yes: bool, cx: &mut Context<Self>) {
        let Some(confirm) = self.confirm.take() else { return };
        if yes {
            let patch = match confirm {
                Confirm::LiveCheck => SettingsPatch { claude_live_check: Some(true), ..SettingsPatch::default() },
                Confirm::Reset(page) => super::reset::patch(page),
            };
            self.save(patch, cx);
        }
        cx.notify();
    }

    /// The page's panels.
    fn body(&mut self, l: &Layout, t: &Waffle, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        match self.page {
            Page::Providers => self.providers_page(l, t, cx),
            Page::Limits => self.limits_page(l, t, window, cx),
            Page::Appearance => self.appearance_page(l, t, window, cx),
            Page::Startup => self.startup_page(l, t, cx),
            Page::Keyboard => self.keyboard_page(l, t, cx),
            Page::Diagnostics => self.diagnostics_page(l, t, cx),
            Page::Mcp | Page::Skills | Page::Permissions => vec![super::workspace::not_yet(l, t).into_any_element()],
        }
    }

    fn head(&self, l: &Layout, t: &Waffle) -> Div {
        let page = self.page;
        let saved_here = self.just_saved() && !l.compact();
        div()
            .flex()
            .flex_wrap()
            .gap(px(16.0))
            .pb(px(if l.short { 14.0 } else { 20.0 }))
            .when(l.compact(), |h| h.items_start())
            .when(!l.compact(), |h| h.items_end())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .gap(px(4.0))
                    .min_w_0()
                    .when(l.compact(), |w| w.w_full())
                    .when(!l.compact(), |w| w.min_w(px(240.0)))
                    .child(serif(page.title(), l.title(), (l.title() * 1.1).round()))
                    .child(div().text_size(px(14.0)).line_height(px(20.0)).text_color(t.muted).child(page.purpose())),
            )
            .when(saved_here, |h| h.child(saved(t)))
    }

    fn dialog(&self, l: &Layout, t: &Waffle, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let confirm = self.confirm?;
        let (title, body, action, look): (SharedString, AnyElement, &str, Look) = match confirm {
            Confirm::LiveCheck => (
                "Turn on the Claude live check?".into(),
                div()
                    .child("Flashboard will send one small request to Claude each time it checks. It uses a little of your plan.")
                    .into_any_element(),
                "Turn on",
                Look::Primary,
            ),
            Confirm::Reset(page) => {
                let (title, body) = super::reset::question(page, &self.current(), t);
                (title.into(), body, super::reset::action(page), Look::DangerFill)
            }
        };
        let compact = l.compact();
        let full = |b: gpui::Stateful<Div>| if compact { b.w_full().justify_center() } else { b };
        let cancel = full(button("dialog-cancel", "Cancel", None, Look::Default, t))
            .on_click(cx.listener(|screen, _, _, cx| screen.answer(false, cx)));
        let yes = full(button("dialog-yes", action, None, look, t)).on_click(cx.listener(|screen, _, _, cx| screen.answer(true, cx)));
        let dismiss = cx.entity().downgrade();
        Some(dialog(
            Dialog { title, body, actions: vec![cancel.into_any_element(), yes.into_any_element()] },
            compact,
            Some(Box::new(move |_, cx: &mut App| {
                let _ = dismiss.update(cx, |screen, cx| screen.answer(false, cx));
            })),
            t,
        ))
    }
}

impl Render for SettingsScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.mode.or(super::forced(self.current().theme)), window);
        let viewport = window.viewport_size();
        let l = Layout::at(f32::from(viewport.width), f32::from(viewport.height));
        if std::mem::take(&mut self.search.leave) {
            window.focus(&self.focus, cx);
        }
        let query = self.query(cx);
        let searching = !query.is_empty();
        let hits = self.hits(&query);
        let index = l.compact() && !self.drilled;
        let column = if index {
            self.index(&l, window, &t, cx)
        } else {
            let (head, body) = if searching {
                (self.results_head(&query, &hits, &l, &t), self.results(&query, &hits, &l, &t, cx))
            } else {
                (self.head(&l, &t), self.body(&l, &t, window, cx))
            };
            let problem = self.problem.map(|text| div().text_size(px(13.0)).text_color(t.alert).child(text));
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .max_w(px(CONTENT_MAX))
                .when(l.compact(), |c| c.child(self.back_bar(&l, &t, cx)))
                .when(l.medium(), |c| c.child(self.picker(&l, window, &t, cx)))
                .child(head)
                .child(div().flex().flex_col().gap(px(l.gap())).children(problem).children(body))
        };
        let frame = div()
            .flex()
            .items_start()
            .gap(px(NAV_GAP))
            .pt(px(l.top()))
            .pb(px(l.bottom()))
            .px(px(l.pad))
            .when(l.nav, |f| f.child(self.nav(&hits, searching, window, &t, cx)))
            .child(column);
        div()
            .id("settings")
            .key_context(super::keys::SCREEN)
            .track_focus(&self.focus)
            .on_action(cx.listener(|screen, _: &super::keys::Back, _, cx| {
                screen.back(cx);
            }))
            .on_action(cx.listener(|screen, _: &super::keys::FocusSearch, window, cx| screen.focus_search(window, cx)))
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .bg(t.desk)
            .child(div().id("settings-scroll").flex_1().min_h_0().overflow_y_scroll().child(frame))
            .children(self.dialog(&l, &t, cx))
    }
}
