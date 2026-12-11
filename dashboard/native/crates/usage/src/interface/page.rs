//! The Usage page ("Usage · wide+"): "Usage at a glance", Claude's and Codex's windows as
//! large meters in two columns, then "Other providers" in four.

use std::rc::Rc;
use std::time::Duration;

use gpui::{div, prelude::*, AnyElement, Context, Div, Entity, FocusHandle, FontWeight, Window};
use waffle::zoom::Borders;
use waffle::px;
use jev_usage_core::ipc::{ProviderKey, SettingsPatch, Snapshot};
use waffle::button::{icon_label_button, small_button, Look};
use waffle::icon::Icon;
use waffle::text::serif;
use waffle::fluid::{Class, CONTENT_MAX};
use waffle::{Mode, Waffle};

use super::detail::{self, History};
use super::first_run as first_run_view;
use super::keys::{Back, DETAIL};
use super::meter::{self, big};
use super::parts::{balance_block, banner, command, copy_button, hide_link, muted_line, name_line, retry_button, BANNER_LINE};
use super::status::{self, Freshness};
use crate::application::ports::{Time, UsageActions, UsageFeed, UsageHistory, UsagePorts, UsageSettings};
use crate::domain::copy::{self, Clock, Notice, NO_SOURCE};
use crate::domain::first_run;
use crate::domain::sizes::{self, Arrangement, DetailSizes, FirstRunSizes, Others, Sizes};
use crate::domain::model::{self, Banner, Page, Provider, Why};
use crate::domain::overview;
use crate::domain::rows::{self, RowTone};
use crate::domain::waffle::Waffle as Dots;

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
        status::refresh(move || actions.refresh_all(), t)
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

    /// A plan provider: its column (medium and up) or its card (compact). When a column
    /// beside it has a banner (`banner_row`), an empty line keeps both columns' meters level.
    fn plan(&self, p: &Provider, sizes: &Sizes, banner_row: bool, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let look = meter::MeterLook::of(sizes);
        let banner = match &p.banner {
            Some(b) => Some(banner(p.key, b, self.hide_in_settings(p, t, cx), &self.actions, t)),
            None => banner_row.then(|| div().min_h(px(BANNER_LINE))),
        };
        let balance = p.balance.as_ref().map(|b| balance_block(&b.amount, &b.caption, b.low, sizes.balance, t));
        match sizes.arrangement {
            Arrangement::Small => {
                let mut card = div()
                    .flex()
                    .flex_col()
                    .pt(px(12.0))
                    .px(px(sizes.card_pad))
                    .pb(px(4.0))
                    .border_w(1.0)
                    .border_color(t.rule)
                    .rounded(px(8.0))
                    .child(self.heading(p, true, t, cx))
                    .children(banner.map(|b| b.my(px(8.0))));
                for (index, m) in p.meters.iter().enumerate() {
                    if index > 0 {
                        card = card.child(div().h(px(1.0)).flex_none().bg(t.rule));
                    }
                    card = card.child(meter::meter(m, look, t));
                }
                card.children(balance)
            }
            Arrangement::Side => div()
                .flex()
                .flex_col()
                .min_w_0()
                .gap(px(sizes.meter_gap))
                .child(title(self.heading(p, false, t, cx), banner))
                .children(p.meters.iter().map(|m| meter::meter(m, look, t)))
                .children(balance),
            Arrangement::Stacked { .. } => div()
                .flex()
                .flex_col()
                .min_w_0()
                // More meters than half the row holds (Antigravity has four) take the whole row.
                .when(p.meters.len() > 2, |plan| plan.col_span_full())
                .gap(px(16.0))
                .child(title(self.heading(p, false, t, cx), banner))
                .child(
                    div()
                        .grid()
                        .group(meter::CARD)
                        .grid_cols(u16::try_from(p.meters.len().max(1)).unwrap_or(2))
                        .gap(px(sizes.meter_gap))
                        .children(p.meters.iter().map(|m| meter::meter(m, look, t)))
                        .children(balance),
                ),
        }
    }

    /// Another provider as a block in the grid (medium and up).
    fn other(&self, p: &Provider, sizes: &Sizes, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let block = div().flex().flex_col().min_w_0().gap(px(8.0)).items_start().child(self.heading(p, false, t, cx));
        if let Some(b) = &p.balance {
            return block.child(big(&b.amount, "", sizes.balance, b.low, t)).child(muted_line(&b.caption, t));
        }
        if p.checking {
            // A small empty grid while the first number is asked for.
            let pending = meter::waffle(Dots::pending(0, 0), CHECKING_PITCH, false, t);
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

    /// Another provider as a list row (compact): name and what it says, then its amount or
    /// one action.
    fn other_row(&self, p: &Provider, last: bool, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let (detail, tone) = match (&p.balance, &p.banner) {
            (Some(b), _) => (Some(b.caption.clone()), t.muted),
            (None, Some(banner)) => {
                let tone = match rows::tone(banner) {
                    RowTone::Stale => t.stale,
                    RowTone::Alert => t.alert,
                    RowTone::Muted => t.muted,
                };
                (Some(rows::notice(&banner.notice.text, p.name).into_owned()), tone)
            }
            (None, None) if p.checking => (Some(format!("Checking {}…", p.name)), t.muted),
            (None, None) => (p.meters.first().map(|m| m.caption.clone()), t.muted),
        };
        let action: Option<AnyElement> = match &p.banner {
            Some(banner) if banner.retry => Some(small_button(gpui::SharedString::from(format!("retry-row-{:?}", p.key)), "Retry", Look::Outline, t)
                .on_click({
                    let actions = Rc::clone(&self.actions);
                    let key = p.key;
                    move |_, _, _| actions.retry(key)
                })
                .into_any_element()),
            Some(Banner { notice: Notice { command: Some(c), .. }, .. }) => {
                let label = gpui::SharedString::from(format!("copy-row-{c}"));
                Some(copy_button(icon_label_button(label, Some(Icon::Copy), "Copy", None, Look::Outline, t).h(px(28.0)).px(px(12.0)), (*c).to_owned()).into_any_element())
            }
            _ => None,
        };
        row(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .flex_1()
                .min_w_0()
                .child(self.heading(p, false, t, cx))
                .children(detail.map(|d| div().text_size(px(13.0)).line_height(px(20.0)).text_color(tone).child(d)))
                // The link's own padding hangs out to the left, so its words line up with the text.
                .children(self.hide_in_settings(p, t, cx).map(|link| div().ml(px(-12.0)).child(link))),
            last,
            t,
        )
        .children(p.balance.as_ref().map(|b| serif(b.amount.clone(), 32.0, 32.0)))
        .children(action)
    }
}

/// A compact list row: min h 56, pad 8 0, a rule under it unless it is the last.
fn row(content: Div, last: bool, t: &Waffle) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(12.0))
        .min_h(px(56.0))
        .py(px(8.0))
        .when(!last, |r| r.border_b_w(1.0).border_color(t.rule))
        .child(content)
}

/// The providers with no source, as a block: the names, then why there is no number.
fn no_source(names: &[&str], t: &Waffle) -> Div {
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .gap(px(4.0))
        .text_size(px(13.0))
        .line_height(px(20.0))
        .text_color(t.muted)
        .child(div().text_size(px(14.0)).font_weight(FontWeight::SEMIBOLD).child(names.join(", ")))
        .children(NO_SOURCE.map(|line| div().child(line)))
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
        let compact = sizes.class == Class::Compact;
        let title = div().text_size(px(14.0)).line_height(px(20.0)).font_weight(FontWeight::SEMIBOLD).child("Usage at a glance");
        // Compact moves the freshness and refresh out of the header, beside the title.
        let title = if compact {
            // While refreshing the line says so, and the button steps aside.
            let refresh = (self.freshness() != Freshness::Refreshing).then(|| self.header_refresh(&t));
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .min_h(px(28.0))
                .child(title)
                .child(div().flex().items_center().gap(px(6.0)).child(status::freshness(&self.freshness_fit(sizes.short_words), &t)).children(refresh))
        } else {
            title
        };
        let body = div()
            .flex()
            .flex_col()
            .w_full()
            .max_w(px(CONTENT_MAX + 2.0 * sizes.pad))
            .mx_auto()
            .gap(px(sizes.gap))
            .pt(px(sizes.top))
            .px(px(sizes.pad))
            .pb(px(sizes.bottom))
            // Its full height, so the page scrolls rather than squeezing it into the window.
            .flex_none()
            .child(title);
        let body = match page {
            Page::Loading => body.child(muted_line("Checking your providers…", &t)),
            Page::Empty => body
                .child(serif("Nothing to watch yet.", 32.0, 36.0))
                .child(muted_line("Every provider is hidden. Turn one on in Settings.", &t)),
            Page::Shown { offline, plans, others, unsupported } => {
                // The offline banner (the System sheet's "State offline"): one chip panel for the
                // whole app, its action beside the words and under them in a compact page.
                let banner = offline.then(|| {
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
                let plans_block = if compact {
                    div().flex().flex_col().gap(px(sizes.provider_gap)).children(plans.iter().map(|p| self.plan(p, &sizes, false, &t, cx)))
                } else {
                    let banner_row = plans.iter().any(|p| p.banner.is_some());
                    // Two plans a row, a plan with more meters than half a row holds alone. The
                    // rows are painted bottom first, so a meter's detail card, which hangs below
                    // it, is drawn over the row under it rather than under it.
                    let mut rows: Vec<Vec<&Provider>> = Vec::new();
                    for p in plans.iter() {
                        match rows.last_mut() {
                            Some(row) if p.meters.len() <= 2 && row.len() == 1 && row[0].meters.len() <= 2 => row.push(p),
                            _ => rows.push(vec![p]),
                        }
                    }
                    let rows: Vec<Div> = rows
                        .into_iter()
                        .map(|row| div().grid().grid_cols(2).gap(px(sizes.provider_gap)).children(row.into_iter().map(|p| self.plan(p, &sizes, banner_row, &t, cx))))
                        .collect();
                    div().flex().flex_col_reverse().gap(px(sizes.provider_gap)).children(rows.into_iter().rev())
                };
                let heading = div()
                    .text_size(px(13.0))
                    .line_height(px(20.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.muted)
                    .child("Other providers");
                let others_block = match sizes.others {
                    Others::List => {
                        let count = others.len() + usize::from(!unsupported.is_empty());
                        let mut list = div().flex().flex_col().mt(px(sizes.others_top)).child(heading.pb(px(4.0)));
                        for (index, p) in others.iter().enumerate() {
                            list = list.child(self.other_row(p, index + 1 == count, &t, cx));
                        }
                        if !unsupported.is_empty() {
                            list = list.child(row(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .flex_1()
                                    .min_w_0()
                                    .child(div().text_size(px(14.0)).font_weight(FontWeight::SEMIBOLD).text_color(t.muted).child(unsupported.join(", ")))
                                    .child(div().text_size(px(13.0)).line_height(px(20.0)).text_color(t.muted).child(NO_SOURCE[0])),
                                true,
                                &t,
                            ));
                        }
                        list
                    }
                    Others::Grid(columns) => div()
                        .flex()
                        .flex_col()
                        .gap(px(sizes.others_heading_gap))
                        .mt(px(sizes.others_top))
                        .pt(px(sizes.others_pad))
                        .border_t_w(1.0)
                        .border_color(t.rule)
                        .child(heading)
                        .child(
                            div()
                                .grid()
                                .grid_cols(u16::try_from(columns).unwrap_or(4))
                                .items_start()
                                .gap(px(sizes.others_gap))
                                .children(others.iter().map(|p| self.other(p, &sizes, &t, cx)))
                                .when(!unsupported.is_empty(), |grid| grid.child(no_source(&unsupported, &t))),
                        ),
                };
                // The detail card of a meter opens over "Other providers"; reversed, the others
                // are placed first in the tree (so painted first) and the plans on top.
                let has_others = !others.is_empty() || !unsupported.is_empty();
                body.children(banner).child(
                    div()
                        .flex()
                        .flex_col_reverse()
                        .gap(px(sizes.gap))
                        .when(has_others, |stack| stack.child(others_block))
                        .child(plans_block),
                )
            }
        };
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

/// A plan column's name with its banner under it, 12 apart (the meters keep their own gap).
fn title(heading: impl IntoElement, banner: Option<Div>) -> Div {
    div().flex().flex_col().gap(px(12.0)).child(heading).children(banner)
}
