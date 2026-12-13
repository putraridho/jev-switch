//! The Usage page ("Usage · wide+"): "Usage at a glance", Claude's and Codex's windows as
//! large meters in two columns, then "Other providers" in four.

use std::rc::Rc;
use std::time::Duration;

use gpui::{div, prelude::*, AnyElement, Context, Div, Entity, FocusHandle, FontWeight, Window};
use waffle::zoom::Borders;
use waffle::px;
use jev_usage_core::ipc::{ProviderKey, SettingsPatch, Snapshot};
use waffle::button::{icon_label_button, Look};
use waffle::icon::Icon;
use waffle::text::serif;
use waffle::fluid::{Class, CONTENT_MAX};
use waffle::{Mode, Waffle};

use super::detail::{self, History};
use super::first_run as first_run_view;
use super::keys::{Back, DETAIL};
use super::meter::{self, big};
use super::parts::{balance_block, banner, command, hide_link, muted_line, name_line, retry_button};
use super::status::{self, Freshness};
use crate::application::ports::{Time, UsageActions, UsageFeed, UsageHistory, UsagePorts, UsageSettings};
use crate::domain::copy::{self, Clock};
use crate::domain::first_run;
use crate::domain::sizes::{self, Arrangement, DetailSizes, FirstRunSizes, Sizes};
use crate::domain::model::{self, Page, Provider, Why};
use crate::domain::overview;
use crate::domain::dashboard::{self, PanelRow, Reset};

/// How often the page redraws on its own, so "1 min ago" and the countdowns move.
const TICK: Duration = Duration::from_secs(20);
/// The pitch of the small grid beside "Checking Antigravity…".
const CHECKING_PITCH: f32 = 7.0;

/// What the page asks of the window around it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UsageEvent {
    /// "Hide in Settings" on a provider's notice: open Settings where providers are switched.
    HideInSettings(ProviderKey),
}

/// The page's view.
pub struct UsagePage {
    feed: Box<dyn UsageFeed>,
    actions: Rc<dyn UsageActions>,
    history: Rc<dyn UsageHistory>,
    settings: Rc<dyn UsageSettings>,
    time: Box<dyn Time>,
    mode: Option<Mode>,
    /// A setting the first run could not save.
    problem: Option<&'static str>,
    /// The provider page that is open, if any.
    detail: Option<Entity<History>>,
    focus: FocusHandle,
}

impl gpui::EventEmitter<UsageEvent> for UsagePage {}

impl UsagePage {
    /// A page over the service's `ports`.
    pub fn new(ports: UsagePorts, mode: Option<Mode>, cx: &mut Context<Self>) -> Self {
        let UsagePorts { feed, actions, history, settings, time } = ports;
        // Redraw on every change of the snapshot or the settings...
        let changes = feed.changed();
        cx.spawn(async move |this, cx| {
            let mut next = changes;
            while next.await {
                let Ok(fresh) = this.update(cx, |page, cx| {
                    cx.notify();
                    page.feed.changed()
                }) else {
                    break;
                };
                next = fresh;
            }
        })
        .detach();
        // ...and now and then, for the relative times.
        cx.spawn(async move |this, cx| loop {
            waffle::presence::until_shown(cx).await;
            cx.background_executor().timer(TICK).await;
            if this.update(cx, |_, cx| cx.notify()).is_err() {
                break;
            }
        })
        .detach();
        Self { feed, actions, history, settings, time, mode, problem: None, detail: None, focus: cx.focus_handle() }
    }

    /// Opens `provider`'s page.
    pub fn open(&mut self, provider: ProviderKey, window: &mut Window, cx: &mut Context<Self>) {
        let history = cx.new(|_| History::new(provider, Rc::clone(&self.history), self.mode));
        cx.observe(&history, |_, _, cx| cx.notify()).detach();
        self.detail = Some(history);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// The provider whose page is open, as the page shows it (a compact header carries its
    /// name and plan).
    pub fn open_provider(&self, cx: &gpui::App) -> Option<Provider> {
        let key = self.detail.as_ref()?.read(cx).provider();
        let (clock, settings) = self.clock();
        match model::page(self.feed.shared_snapshot().as_deref(), &settings, &clock) {
            Page::Shown { plans, others, .. } => plans.into_iter().chain(others).find(|p| p.key == key),
            Page::Loading | Page::Empty => None,
        }
    }

    /// Escape: closes the open menu first, then the provider's page.
    fn back(&mut self, cx: &mut Context<Self>) {
        let menu_closed = self.detail.as_ref().is_some_and(|history| history.update(cx, |h, cx| h.close_menu(cx)));
        if !menu_closed {
            self.close(cx);
        }
    }

    /// Back to the overview.
    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.detail = None;
        cx.notify();
    }

    /// Saves `patch`, saying `refused` under the switch if it cannot be saved. The new settings
    /// arrive through the feed; the page redraws once the answer is in either way.
    fn save(&mut self, patch: SettingsPatch, refused: &'static str, cx: &mut Context<Self>) {
        let answer = self.settings.update(patch);
        cx.spawn(async move |this, cx| {
            let saved = answer.await.is_ok();
            let _ = this.update(cx, |page, cx| {
                page.problem = (!saved).then_some(refused);
                cx.notify();
            });
        })
        .detach();
    }

    /// Whether the first-run screen shows instead of the overview.
    fn first_run(&self) -> bool {
        first_run::shown(self.feed.shared_snapshot().as_deref(), &self.feed.settings())
    }

    fn first_run_screen(&self, snapshot: &Snapshot, window: &Window, t: &Waffle, cx: &mut Context<Self>) -> AnyElement {
        let viewport = waffle::viewport(window);
        let sizes = FirstRunSizes::at(f32::from(viewport.width), f32::from(viewport.height));
        let rows = first_run::rows(snapshot);
        let autostart = self.feed.settings().autostart;
        let parts = first_run_view::Parts {
            rows: &rows,
            autostart,
            problem: self.problem,
            toggle: Box::new(cx.listener(move |page, _, _, cx| {
                page.save(SettingsPatch { autostart: Some(!autostart), ..SettingsPatch::default() }, first_run::AUTOSTART_REFUSED, cx);
            })),
            proceed: Box::new(cx.listener(|page, _, _, cx| {
                page.save(SettingsPatch { first_run_seen: Some(true), ..SettingsPatch::default() }, first_run::CONTINUE_REFUSED, cx);
            })),
        };
        first_run_view::screen(parts, &sizes, t)
    }

    fn clock(&self) -> (Clock<'_>, jev_usage_core::ipc::Settings) {
        let settings = self.feed.settings();
        (Clock { now: self.time.now(), local: self.time.local(), hour: settings.hour_cycle }, settings)
    }

    /// The warn level, for the header's legend.
    pub fn warn_at(&self) -> u8 {
        u8::try_from((self.feed.settings().warn_bp + 50) / 100).unwrap_or(80)
    }

    /// The header's freshness line, in full.
    pub fn freshness(&self) -> Freshness {
        self.freshness_fit(false)
    }

    /// The freshness line, without "Updated" when there is `short` room.
    fn freshness_fit(&self, short: bool) -> Freshness {
        // Nothing has been read yet on the first run.
        let Some(snapshot) = self.feed.shared_snapshot().filter(|_| !self.first_run()) else {
            return Freshness::Nothing;
        };
        let (clock, _) = self.clock();
        let newest = overview::newest_reading_at(&snapshot);
        match newest {
            _ if overview::refreshing(&snapshot) => Freshness::Refreshing,
            Some(at) if overview::all_offline(&snapshot) => Freshness::Offline(clock.time_of_day(at)),
            Some(at) => {
                let (text, old) = copy::freshness(at, &clock);
                Freshness::Read { text: sizes::fit_freshness(&text, short).to_owned(), old }
            }
            None => Freshness::Nothing,
        }
    }

    /// The header's legend.
    pub fn header_legend(&self, t: &Waffle) -> Div {
        status::legend(self.warn_at(), t)
    }

    /// The header's warning mark without its words (medium).
    pub fn header_mark(&self, t: &Waffle) -> Div {
        status::mark(t)
    }

    /// The header's freshness line.
    pub fn header_freshness(&self, t: &Waffle) -> Div {
        status::freshness(&self.freshness(), t)
    }

    /// The header's freshness line in a window `width` px wide (short where room is tight).
    pub fn header_freshness_at(&self, width: f32, t: &Waffle) -> Div {
        status::freshness(&self.freshness_fit(sizes::short_words(width)), t)
    }

    /// The header's refresh button.
    pub fn header_refresh(&self, t: &Waffle) -> impl IntoElement {
        let actions = Rc::clone(&self.actions);
        status::refresh(move || actions.refresh_all(), self.freshness() == Freshness::Refreshing, t)
    }

    /// Reads every provider again (the Settings header's "↻").
    pub fn refresh_all(&self) {
        self.actions.refresh_all();
    }

    /// The name line as the way into the provider's page: on hover an arrow comes in (its
    /// room is always kept, so nothing shifts); compact cards always show it.
    fn heading(&self, p: &Provider, arrow: bool, t: &Waffle, cx: &mut Context<Self>) -> AnyElement {
        let key = p.key;
        let group = format!("heading-{key:?}");
        let faint = t.faint;
        div()
            .id(gpui::SharedString::from(group.clone()))
            .group(group.clone())
            .flex()
            .items_center()
            .gap(px(6.0))
            .cursor_pointer()
            .child(name_line(p, t))
            .child(
                div()
                    .when(!arrow, |a| a.invisible().group_hover(group, |style| style.visible()))
                    .child(Icon::Arrow.draw(14.0, faint)),
            )
            .on_click(cx.listener(move |this, _, window, cx| this.open(key, window, cx)))
            .into_any_element()
    }

    /// "Hide in Settings" under a provider's notice, when the notice offers it.
    fn hide_in_settings(&self, p: &Provider, t: &Waffle, cx: &mut Context<Self>) -> Option<AnyElement> {
        let key = p.key;
        p.banner.as_ref().filter(|b| b.hide).map(|_| {
            hide_link(gpui::SharedString::from(format!("hide-{key:?}")), t)
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(UsageEvent::HideInSettings(key))))
                .into_any_element()
        })
    }

    /// What another provider shows beside its name: its balance, its first number being
    /// asked for, its notice, or its meters.
    fn other(&self, p: &Provider, sizes: &Sizes, wide: bool, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let block = div().flex().flex_col().min_w_0().gap(px(8.0)).items_start();
        if let Some(b) = &p.balance {
            let size = if wide { 40.0 } else { sizes.balance.min(40.0) };
            return block.child(
                div()
                    .flex()
                    .items_end()
                    .gap(px(8.0))
                    .child(big(&b.amount, "", size, b.low, t))
                    .child(div().pb(px(4.0)).text_size(px(13.0)).text_color(t.muted).child(b.caption.clone())),
            );
        }
        if p.checking {
            // A small empty grid while the first number is asked for.
            let pending = meter::loading_waffle(CHECKING_PITCH, t);
            return block.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .text_size(px(13.0))
                    .text_color(t.muted)
                    .child(pending)
                    .child(format!("Checking {}…", p.name)),
            );
        }
        match &p.banner {
            Some(banner) if banner.why != Why::Stale => block
                .child(div().text_size(px(14.0)).line_height(px(20.0)).child(banner.notice.text.clone()))
                .children(banner.notice.command.map(|c| command(c, t)))
                .when(banner.retry || banner.hide, |b| {
                    b.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .mt(px(4.0))
                            .when(banner.retry, |row| row.child(retry_button(p.key, &self.actions, t)))
                            .children(self.hide_in_settings(p, t, cx)),
                    )
                }),
            Some(b) => block.child(banner(p.key, b, self.hide_in_settings(p, t, cx), &self.actions, t)),
            None => block.children(p.meters.iter().map(|m| meter::meter(m, meter::MeterLook::of(sizes), t))),
        }
    }

}

impl Render for UsagePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.mode, window);
        let snapshot = self.feed.shared_snapshot();
        let (clock, settings) = self.clock();
        if let Some(snapshot) = snapshot.as_deref().filter(|s| first_run::shown(Some(s), &settings)) {
            let screen = self.first_run_screen(snapshot, window, &t, cx);
            return div().id("usage-first-run").flex().flex_col().flex_1().min_h_0().child(screen);
        }
        let page = model::page(snapshot.as_deref(), &settings, &clock);
        if let (Some(history), Page::Shown { plans, others, .. }) = (self.detail.clone(), &page) {
            let key = history.read(cx).provider();
            if let Some(p) = plans.iter().chain(others).find(|p| p.key == key) {
                let viewport = waffle::viewport(window);
                let sizes = DetailSizes::at(f32::from(viewport.width));
                let column = history.update(cx, |h, cx| {
                    h.sync(&p.history, cx);
                    h.column(&clock, &sizes, window, cx)
                });
                let back = cx.listener(|this, _, _, cx| this.close(cx));
                let parts = detail::Parts {
                    provider: p,
                    history: column.into_any_element(),
                    freshness: self.header_freshness(&t).into_any_element(),
                    actions: &self.actions,
                };
                return div()
                    .id("usage-detail")
                    .key_context(DETAIL)
                    .track_focus(&self.focus)
                    .on_action(cx.listener(|this, _: &Back, _, cx| this.back(cx)))
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(detail::page(parts, &sizes, back, &t));
            }
        }
        let viewport = waffle::viewport(window);
        let sizes = Sizes::at(f32::from(viewport.width), f32::from(viewport.height));
        let wide = f32::from(viewport.width) >= WIDE_FROM;
        let compact = sizes.class == Class::Compact;
        let pad = if wide { WIDE_PAD } else { sizes.pad };
        // The page bar: the serif title on a wide page, the quiet one beside the freshness on a
        // narrower one. While refreshing the line says so, and the button steps aside.
        let refresh = (self.freshness() != Freshness::Refreshing).then(|| self.header_refresh(&t));
        let fresh = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(status::freshness(&self.freshness_fit(sizes.short_words), &t))
            .children(refresh);
        let bar = if wide {
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .h(px(BAR))
                .flex_none()
                .child(serif("Usage", 32.0, 40.0))
                .child(fresh)
        } else {
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .min_h(px(28.0))
                .child(div().text_size(px(14.0)).line_height(px(20.0)).font_weight(FontWeight::SEMIBOLD).child("Usage at a glance"))
                .child(fresh)
        };
        let body = div()
            .flex()
            .flex_col()
            .w_full()
            .max_w(px(CONTENT_MAX + 2.0 * pad))
            .mx_auto()
            .px(px(pad))
            .pt(px(if wide { 0.0 } else { sizes.top }))
            .pb(px(if wide { WIDE_BOTTOM } else { sizes.bottom }))
            // Its full height, so the page scrolls rather than squeezing it into the window.
            .flex_none()
            .child(bar);
        let blocks = div().flex().flex_col().gap(px(if wide { WIDE_GAP } else { sizes.gap })).pt(px(if wide { WIDE_TOP } else { sizes.gap }));
        let blocks = match page {
            Page::Loading => blocks.child(muted_line("Checking your providers…", &t)),
            Page::Empty => blocks
                .child(serif("Nothing to watch yet.", 32.0, 36.0))
                .child(muted_line("Every provider is hidden. Turn one on in Settings.", &t)),
            Page::Shown { offline, plans, others, unsupported } => {
                // The offline banner (the System sheet's "State offline"): one chip panel for the
                // whole app, its action beside the words and under them in a compact page.
                let offline = offline.then(|| {
                    div()
                        .flex()
                        .when(compact, |panel| panel.flex_col().items_start().gap(px(8.0)))
                        .when(!compact, |panel| panel.items_center().justify_between().gap(px(12.0)))
                        .p(px(12.0))
                        .when(!compact, |panel| panel.px(px(16.0)))
                        .rounded(px(8.0))
                        .bg(t.chip)
                        .text_size(px(13.0))
                        .line_height(px(20.0))
                        .child("You're offline. Showing the last readings.")
                        .child(self.retry_all_button(&t))
                });
                // Each plan's stale or failure line, above everything it is about.
                let notices: Vec<Div> = plans
                    .iter()
                    .filter_map(|p| p.banner.as_ref().map(|b| banner(p.key, b, self.hide_in_settings(p, &t, cx), &self.actions, &t)))
                    .collect();
                let notices = (!notices.is_empty()).then(|| div().flex().flex_col().gap(px(8.0)).children(notices));
                let hero = self.hero(&plans, &clock, wide, &sizes, &t, cx);
                let windows = self.all_windows(&plans, wide, &t, cx);
                let others = self.others(&others, &unsupported, wide, &sizes, &t, cx);
                // A meter's detail card hangs below it: reversed, the later blocks are painted
                // first and the ones above them on top.
                blocks.children(offline).children(notices).child(
                    div()
                        .flex()
                        .flex_col_reverse()
                        .gap(px(if wide { WIDE_GAP } else { sizes.gap }))
                        .children(others)
                        .child(windows)
                        .children(hero),
                )
            }
        };
        let body = body.child(blocks);
        let backdrop = super::backdrop::backdrop(snapshot.as_deref(), &t, window, cx);
        div().id("usage").relative().flex().flex_col().flex_1().min_h_0().overflow_y_scroll().child(backdrop).child(body)
    }
}

impl UsagePage {
    fn retry_all_button(&self, t: &Waffle) -> AnyElement {
        let actions = Rc::clone(&self.actions);
        icon_label_button("retry-all", None, "Retry now", None, Look::Outline, t)
            .on_click(move |_, _, _| actions.refresh_all())
            .into_any_element()
    }
}


/// From this width (beside the side panel) the page takes the wide dashboard: the serif page
/// bar, the hero beside the next resets, and each plan's windows on one row.
const WIDE_FROM: f32 = 900.0;
/// The wide page's side padding.
const WIDE_PAD: f32 = 56.0;
/// The wide page bar's height.
const BAR: f32 = 72.0;
/// Under the wide page bar.
const WIDE_TOP: f32 = 24.0;
/// Under the wide page's last block.
const WIDE_BOTTOM: f32 = 64.0;
/// Between the wide page's blocks.
const WIDE_GAP: f32 = 48.0;
/// The hero's waffle pitch and number on a wide page.
const HERO_PITCH: f32 = 20.0;
const HERO_NUMBER: f32 = 96.0;
/// The small waffles of "All windows".
const SMALL_PITCH: f32 = 7.0;
/// The name column of "All windows" and "Other providers".
const NAME_COLUMN: f32 = 150.0;
/// The "Next resets" column beside the hero.
const RESETS_COLUMN: f32 = 400.0;

impl UsagePage {
    /// Each provider's line for the side panel, from the same page the overview draws.
    pub fn panel_rows(&self) -> Vec<PanelRow> {
        let snapshot = self.feed.shared_snapshot();
        let (clock, settings) = self.clock();
        match model::page(snapshot.as_deref(), &settings, &clock) {
            Page::Shown { plans, others, unsupported, .. } => dashboard::panel_rows(&plans, &others, &unsupported),
            Page::Loading | Page::Empty => Vec::new(),
        }
    }

    /// The hero: the window closest to its limit, big, with what resets today beside it (wide)
    /// or under it.
    fn hero(&self, plans: &[Provider], clock: &Clock<'_>, wide: bool, sizes: &Sizes, t: &Waffle, cx: &mut Context<Self>) -> Option<Div> {
        let closest = dashboard::closest(plans);
        let resets = dashboard::resets_today(plans, clock);
        if closest.is_none() && resets.is_empty() {
            return None;
        }
        let left = closest.map(|c| {
            // The number says it in the alert colour; the badge would say it twice.
            let mut shown = c.meter.clone();
            shown.badge = false;
            let (pitch, number) = match (wide, sizes.class) {
                (true, _) => (HERO_PITCH, HERO_NUMBER),
                (false, Class::Compact) => (12.0, 48.0),
                (false, _) => (16.0, 64.0),
            };
            let look = meter::MeterLook { arrangement: Arrangement::Side, pitch, number, marks: true };
            div()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .min_w_0()
                .child(small_heading("Closest to a limit", t))
                .child(self.heading(c.provider, true, t, cx))
                .child(meter::meter(&shown, look, t))
        });
        let next = self.next_resets(&resets, dashboard::weekly_days(plans, clock), wide, t, cx);
        Some(if wide {
            div()
                .flex()
                .items_start()
                .gap(px(56.0))
                .children(left.map(|l| l.flex_1()))
                .child(next.w(px(RESETS_COLUMN)).flex_none())
        } else {
            div().flex().flex_col().gap(px(32.0)).children(left).child(next)
        })
    }

    /// "Next resets": today's resets, soonest first, each a way into its provider's page, then
    /// the days the weekly windows reset.
    fn next_resets(&self, resets: &[Reset], weekly: Option<String>, wide: bool, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let head = if wide {
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(small_heading("Next resets", t))
                .child(div().text_size(px(13.0)).line_height(px(20.0)).text_color(t.faint).child("Today"))
        } else {
            small_heading("Next resets today", t)
        };
        let line = || div().flex().items_center().gap(px(12.0)).py(px(12.0)).border_t_w(1.0).border_color(t.rule).text_size(px(13.0)).line_height(px(20.0));
        let mut list = div().flex().flex_col().border_b_w(1.0).border_color(t.rule);
        if resets.is_empty() {
            list = list.child(line().text_color(t.muted).child("Nothing else resets today."));
        }
        for (index, reset) in resets.iter().enumerate() {
            let key = reset.key;
            list = list.child(
                line()
                    .id(gpui::ElementId::NamedInteger("next-reset".into(), index as u64))
                    .cursor_pointer()
                    .hover(|style| style.bg(t.chip))
                    .child(div().w(px(80.0)).flex_none().font_weight(FontWeight::SEMIBOLD).child(reset.time.clone()))
                    .child(div().flex_1().min_w_0().truncate().child(reset.label.clone()))
                    .child(div().flex_none().text_color(t.muted).child(reset.value.clone()))
                    .on_click(cx.listener(move |this, _, window, cx| this.open(key, window, cx))),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(head)
            .child(list)
            .children(weekly.map(|w| div().text_size(px(13.0)).line_height(px(20.0)).text_color(t.faint).child(w)))
    }

    /// "All windows": a row for each plan, its name then its windows' small meters.
    fn all_windows(&self, plans: &[Provider], wide: bool, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let head = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .pb(px(8.0))
            .child(div().text_size(px(14.0)).line_height(px(20.0)).font_weight(FontWeight::SEMIBOLD).child("All windows"))
            .child(status::legend(self.warn_at(), t));
        let look = meter::MeterLook { arrangement: Arrangement::Small, pitch: SMALL_PITCH, number: 24.0, marks: false };
        let rows = plans.iter().map(|p| {
            let meters = div()
                .grid()
                .grid_cols(if wide { 4 } else { 2 })
                .gap_x(px(16.0))
                .flex_1()
                .min_w_0()
                .children(p.meters.iter().map(|m| meter::meter(m, look, t)))
                .children(p.balance.as_ref().map(|b| balance_block(&b.amount, &b.caption, b.low, 24.0, t)));
            let name = div().pt(px(12.0)).child(self.heading(p, false, t, cx));
            let row = div().flex().py(px(8.0)).border_t_w(1.0).border_color(t.rule);
            if wide {
                row.items_start().gap(px(16.0)).child(name.w(px(NAME_COLUMN)).flex_none()).child(meters)
            } else {
                row.flex_col().child(name).child(meters)
            }
        });
        div().flex().flex_col().child(head).children(rows)
    }

    /// "Other providers": each one's name then what it shows, and one quiet line for the
    /// providers with no usage source.
    fn others(&self, others: &[Provider], unsupported: &[&str], wide: bool, sizes: &Sizes, t: &Waffle, cx: &mut Context<Self>) -> Option<Div> {
        if others.is_empty() && unsupported.is_empty() {
            return None;
        }
        let rows = others.iter().map(|p| {
            let name = div().child(self.heading(p, false, t, cx));
            let row = div().flex().py(px(12.0)).border_t_w(1.0).border_color(t.rule);
            let body = self.other(p, sizes, wide, t, cx);
            if wide {
                row.items_start().gap(px(16.0)).child(name.w(px(NAME_COLUMN)).flex_none()).child(body.flex_1())
            } else {
                row.flex_col().gap(px(8.0)).child(name).child(body)
            }
        });
        let none = (!unsupported.is_empty()).then(|| {
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .py(px(12.0))
                .border_t_w(1.0)
                .border_color(t.rule)
                .text_size(px(13.0))
                .line_height(px(20.0))
                .text_color(t.faint)
                .child(Icon::Dash.draw(14.0, t.faint))
                .child(format!("No usage source yet for {}", names(unsupported)))
        });
        Some(div().flex().flex_col().child(small_heading("Other providers", t).pb(px(8.0))).children(rows).children(none))
    }
}

/// A block's quiet heading: 13/500 muted.
fn small_heading(text: &'static str, t: &Waffle) -> Div {
    div().text_size(px(13.0)).line_height(px(20.0)).font_weight(FontWeight::MEDIUM).text_color(t.muted).child(text)
}

/// "Grok", "Grok and Antigravity", "A, B and C".
fn names(list: &[&str]) -> String {
    match list {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}
