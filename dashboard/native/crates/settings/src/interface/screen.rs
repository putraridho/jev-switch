//! The Settings screen: which page is open, the edits in progress, the confirm dialog, and
//! the frame around the page at each width (nav, picker, or index and drill-in).

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{div, prelude::*, relative, AnyElement, App, Context, Div, EventEmitter, FocusHandle, Focusable, ScrollHandle, SharedString, Window};
use waffle::zoom::Borders;
use waffle::px;
use jev_usage_core::ipc::{ProviderKey, Settings, SettingsPatch, Snapshot};
use waffle::button::{button, Look};
use waffle::dialog::{dialog_as, lifted, Card, Dialog};
use waffle::fluid::header_height;
use waffle::text::serif;
use waffle::{Mode, Waffle};

use flashboard_usage::application::ports::{Time, UsageActions, UsageFeed, UsageSettings};
use flashboard_usage::domain::copy::Clock;

use super::parts::{saved, NORMAL_LINE};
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
    /// Go back to Chat to use that provider ("Use Codex in this chat" on the ready sheet).
    UseInChat(ProviderKey),
    /// Change the folder the Workspace pages apply to: Chat's folder picker ("Change").
    ChangeFolder,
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
    /// The provider setup sheet on screen.
    pub(super) setup: Option<crate::domain::setup::Sheet>,
    /// What the setup sheet's job has printed or failed with, when no job is running.
    pub(super) setup_live: crate::domain::setup::Live,
    /// The setup sheet's running install or sign-in.
    pub(super) setup_job: Option<super::setup::SetupJob>,
    /// Running the sheet's commands and keeping its key.
    pub(super) setup_ports: crate::application::setup::SetupPorts,
    /// The sheet's API key field (masked).
    pub(super) setup_key: gpui::Entity<waffle::field::TextField>,
    /// The field is emptied at the next frame.
    pub(super) setup_forget_key: bool,
    /// The design's frame fills the field with this at the next frame.
    pub(super) setup_prefill: Option<&'static str>,
    /// Only the sheet's card is drawn (the design's card frames).
    pub(super) card_only: bool,
    /// When a change was last saved, for "Saved".
    pub(super) saved_at: Option<Instant>,
    /// The design's frames show "Saved" without a change: until the first real save.
    saved_pinned: bool,
    /// A change the service refused.
    pub(super) problem: Option<&'static str>,
    /// The marks being edited on Limits & alerts.
    pub(super) marks: super::limits::MarksEdit,
    focus: FocusHandle,
    /// Where the page is scrolled to.
    pub(super) scroll: ScrollHandle,
    /// The feed ended: nothing more will come, so the app's status can't be read.
    pub(super) status_lost: bool,
    /// The search field.
    pub(super) search: super::search::Search,
    pub(super) workspace: super::workspace::Workspace,
    /// The Keyboard page's group and recorder.
    pub(super) keys: super::keyboard::KeyEdit,
    /// About's update and history rows.
    pub(super) about: super::updates::About,
    /// The phone server, pairing and the paired phones.
    pub(super) phones: Rc<dyn crate::application::phone::Phones>,
    /// The phones' generation the Phone page last drew.
    pub(super) phone_seen: u64,
    /// Looks at the phones while the Phone page is open.
    pub(super) phone_watch: Option<gpui::Task<()>>,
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
        let SettingsPorts { feed, settings, actions, time, system, workspace, setup, updates, storage, phones } = ports;
        let setup_key = cx.new(|cx| {
            let mut field = waffle::field::TextField::new("Paste your key", mode, cx);
            field.set_masked(true, cx);
            field
        });
        cx.subscribe(&setup_key, |screen, _, event: &waffle::field::FieldEvent, cx| screen.on_key_field(event, cx)).detach();
        let changes = feed.changed();
        Self::watch(changes, cx);
        let live = !system.design_moment();
        let mut screen = Self {
            saved_pinned: system.design_moment(),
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
            setup: None,
            setup_live: crate::domain::setup::Live::default(),
            setup_job: None,
            setup_ports: setup,
            setup_key,
            setup_forget_key: false,
            setup_prefill: None,
            card_only: false,
            saved_at: None,
            problem: None,
            marks: super::limits::MarksEdit::new(cx),
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            status_lost: false,
            search: super::search::Search::new(cx),
            workspace: super::workspace::Workspace::new(workspace, cx),
            keys: super::keyboard::KeyEdit::new(cx),
            about: super::updates::About::new(updates, storage),
            phones,
            phone_seen: 0,
            phone_watch: None,
        };
        screen.load_history(cx);
        if live {
            screen.auto_check(cx);
        }
        screen
    }

    /// Redraws at each change of the feed; once it ends, Diagnostics says it can't read the
    /// app's status.
    pub(super) fn watch(changes: flashboard_usage::application::ports::Changed, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let mut next = changes;
            while next.await {
                let Ok(fresh) = this.update(cx, |screen, cx| {
                    screen.status_lost = false;
                    cx.notify();
                    screen.feed.changed()
                }) else {
                    return;
                };
                next = fresh;
            }
            let _ = this.update(cx, |screen, cx| {
                screen.status_lost = true;
                cx.notify();
            });
        })
        .detach();
    }

    /// Opens `page` (at compact, drilled into).
    pub fn open(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
        self.drilled = true;
        self.picker_open = false;
        self.marks.leave();
        self.scroll.set_offset(gpui::point(px(0.0), px(0.0)));
        if page == Page::Diagnostics {
            self.load_history(cx);
        }
        cx.notify();
    }

    /// Compact: back to the index of pages.
    pub fn show_index(&mut self, cx: &mut Context<Self>) {
        self.drilled = false;
        cx.notify();
    }

    /// The states [`Self::show_state`] knows, for the app's `--settings <page>-<state>` option.
    pub const DESIGN_STATES: [&'static str; 14] = [
        "detail", "add", "signin", "remove", "empty", "setup-install", "setup-signin", "setup-key", "setup-ready", "card-install", "card-signin", "card-key", "card-ready", "clash",
    ];

    /// Opens one of the design's states of the page: `detail` (a row of MCP servers, skills or
    /// rules open) or `setup-<install|signin|key|ready>` (the provider setup sheet).
    pub fn show_state(&mut self, state: &str, cx: &mut Context<Self>) {
        let card = state.strip_prefix("card-");
        match card.or_else(|| state.strip_prefix("setup-")) {
            Some(step) => {
                self.setup = crate::infrastructure::fixture::design_sheet(step);
                self.setup_live = crate::infrastructure::fixture::design_live();
                self.card_only = card.is_some();
                if step == "key" {
                    // The design's refused key, 20 bullets and its last four.
                    self.setup_prefill = Some("sk-xxxxxxxxxxxxxxxx3f9a");
                }
            }
            None if state == "clash" => self.show_clash(cx),
            None => self.workspace.show_design_state(self.page, state),
        }
        cx.notify();
    }

    /// Escape: closes the dialog, then the picker, then (compact) goes back to the index.
    pub fn back(&mut self, cx: &mut Context<Self>) -> bool {
        let handled = if self.workspace.back(self.page) || self.confirm.take().is_some() || self.setup.take().is_some() || std::mem::take(&mut self.picker_open) {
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
        // The single-key switch takes effect on the keys at once.
        if let Some(on) = patch.shortcuts {
            command::set_singles(cx, on);
        }
        let answer = self.settings.update(patch);
        cx.spawn(async move |this, cx| {
            let saved = answer.await.is_ok();
            let _ = this.update(cx, |screen, cx| {
                screen.problem = (!saved).then_some("Couldn't save that change. Try again.");
                screen.saved_at = saved.then(Instant::now);
                screen.saved_pinned = false;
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
        (self.saved_pinned && matches!(self.page, Page::Limits | Page::Appearance)) || self.saved_at.is_some_and(|at| at.elapsed() < SAVED_FOR)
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
        self.keys.guard(self.page == Page::Keyboard, window, cx);
        match self.page {
            Page::Providers => self.providers_page(l, t, cx),
            Page::Limits => self.limits_page(l, t, window, cx),
            Page::Appearance => self.appearance_page(l, t, window, cx),
            Page::Startup => self.startup_page(l, t, cx),
            Page::Keyboard => self.keyboard_page(l, t, cx),
            Page::Phone => self.phone_page(l, t, cx),
            Page::Diagnostics => self.diagnostics_page(l, t, cx),
            Page::Mcp | Page::Skills | Page::Permissions => self.workspace_page(l, t, window, cx),
        }
    }

    fn head(&self, l: &Layout, t: &Waffle, cx: &mut Context<Self>) -> Div {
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
                    .when(l.compact() && !matches!(page, Page::Mcp | Page::Skills | Page::Permissions), |w| w.w_full())
                    .when(!l.compact(), |w| w.min_w(px(240.0)))
                    .child(serif(page.title(), l.title(), (l.title() * 1.1).round()))
                    .child(div().text_size(px(14.0)).line_height(px(20.0)).text_color(t.muted).child(page.purpose()))
                    .children(self.workspace_scope(t, cx)),
            )
            .when(saved_here, |h| h.child(saved(t)))
            .children(self.workspace_actions(l, t))
    }

    /// The condensed head a scrolled page keeps at the top: its title, its group, "Saved".
    fn sticky_head(&self, l: &Layout, t: &Waffle) -> Div {
        let page = self.page;
        div()
            .absolute()
            .top_0()
            .left(px(if l.nav { 0.0 } else { l.pad }))
            .w(px(l.room.min(CONTENT_MAX)))
            .h(px(Layout::STICKY))
            .flex()
            .items_center()
            .gap(px(12.0))
            .bg(t.desk)
            .border_b_w(1.0)
            .border_color(t.rule)
            .shadow(vec![gpui::BoxShadow { color: t.sheet, offset: gpui::point(px(0.0), px(6.0)), blur_radius: px(12.0), spread_radius: px(-10.0), inset: false }])
            .child(div().text_size(px(15.0)).font_weight(gpui::FontWeight::SEMIBOLD).child(page.title()))
            .child(div().text_size(px(13.0)).text_color(t.muted).child(page.where_line()))
            .child(div().flex_1())
            .when(self.just_saved(), |h| h.child(saved(t)))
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
        Some(lifted(
            header_height(l.class, l.short),
            dialog_as(
                Card::SETTINGS,
                Dialog { title, body, actions: vec![cancel.into_any_element(), yes.into_any_element()] },
                compact,
                Some(Box::new(move |_, cx: &mut App| {
                    let _ = dismiss.update(cx, |screen, cx| screen.answer(false, cx));
                })),
                t,
            ),
        ))
    }
}

impl Render for SettingsScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow_folder(cx);
        self.draw(window, cx)
    }
}

impl SettingsScreen {
    /// The whole screen, or only the setup card in the design's card frames.
    fn draw(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = Waffle::for_window(self.mode.or(super::forced(self.current().theme)), window);
        self.sync_key_field(window, cx);
        if self.card_only {
            if let Some(card) = self.setup_card_alone(&t) {
                // The design's card frames show the card alone: it covers the host's header too.
                return div().absolute().inset_0().child(card).into_any_element();
            }
        }
        let viewport = waffle::viewport(window);
        let l = Layout::at(f32::from(viewport.width), f32::from(viewport.height));
        if std::mem::take(&mut self.search.leave) {
            window.focus(&self.focus, cx);
        }
        let query = self.query(cx);
        let searching = !query.is_empty();
        let hits = self.hits(&query);
        // Compact: the index, or a page (or the search's results) drilled into.
        let index = l.compact() && !self.drilled && !searching;
        let back = l.compact() && !index;
        let column = if index {
            self.index(window, &t, cx)
        } else {
            let (head, body) = if searching {
                (self.results_head(&query, &hits, &l, &t), self.results(&query, &hits, &l, &t, cx))
            } else {
                (self.head(&l, &t, cx), self.body(&l, &t, window, cx))
            };
            let problem = self.problem.map(|text| div().text_size(px(13.0)).text_color(t.alert).child(text));
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .max_w(px(self.column_max(&l, cx)))
                .when(l.medium(), |c| c.child(self.picker(&l, window, &t, cx)))
                .when(l.compact() && searching, |c| c.child(div().pb(px(14.0)).child(self.search_box(40.0, false, window, &t, cx))))
                .child(head)
                .child(div().flex().flex_col().gap(px(l.gap())).children(problem).children(body))
        };
        // The page scrolls on its own; the nav (wide and up) and the back bar (compact) stay.
        let scrolled = -f32::from(self.scroll.offset().y);
        let sticky = !l.compact() && !index && !searching && scrolled > l.head_scrolled();
        let nav = l.nav.then(|| {
            div()
                .id("settings-nav")
                .flex_none()
                .overflow_y_scroll()
                .pt(px(l.top()))
                .pb(px(l.bottom()))
                .pl(px(l.pad))
                .pr(px(NAV_GAP))
                .child(self.nav(&hits, searching, window, &t, cx))
        });
        let page = div()
            .id("settings-scroll")
            .track_scroll(&self.scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(
                div()
                    .flex()
                    .items_start()
                    .when(!back, |f| f.pt(px(l.top())))
                    .pb(px(l.bottom()))
                    .pr(px(l.pad))
                    .when(!l.nav, |f| f.pl(px(l.pad)))
                    .child(column)
                    .children(self.workspace_side(&l, &t, window, cx)),
            );
        let main = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .when(back, |m| m.pt(px(l.top())).child(self.back_bar(&l, &t, cx)))
            .child(page)
            .when(sticky, |m| m.child(self.sticky_head(&l, &t)));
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
            .line_height(relative(NORMAL_LINE))
            .child(div().flex().flex_1().min_h_0().children(nav).child(main))
            .children(self.dialog(&l, &t, cx))
            .children(self.workspace_overlay(&l, &t, window, cx))
            .children(self.setup_sheet(&t, cx))
            .into_any_element()
    }
}
