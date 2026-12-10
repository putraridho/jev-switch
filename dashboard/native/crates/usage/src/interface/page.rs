//! The Usage page ("Usage · wide+"): "Usage at a glance", Claude's and Codex's windows as
//! large meters in two columns, then "Other providers" in four.

use std::rc::Rc;
use std::time::Duration;

use gpui::{div, prelude::*, px, AnyElement, Context, Div, Entity, FocusHandle, FontWeight, Window};
use jev_usage_core::ipc::ProviderKey;
use waffle::button::{icon_label_button, Look};
use waffle::icon::Icon;
use waffle::text::serif;
use waffle::{Mode, Waffle};

use super::detail::{self, History};
use super::keys::{Back, DETAIL};
use super::meter::{self, big};
use super::parts::{balance_block, banner, command, muted_line, name_line, retry_button};
use super::status::{self, Freshness};
use crate::application::ports::{Time, UsageActions, UsageFeed, UsageHistory, UsagePorts};
use crate::domain::copy::{self, Clock, NO_SOURCE};
use crate::domain::model::{self, Page, Provider};
use crate::domain::overview;

/// How often the page redraws on its own, so "1 min ago" and the countdowns move.
const TICK: Duration = Duration::from_secs(20);

/// The page's view.
pub struct UsagePage {
    feed: Box<dyn UsageFeed>,
    actions: Rc<dyn UsageActions>,
    history: Rc<dyn UsageHistory>,
    time: Box<dyn Time>,
    mode: Option<Mode>,
    /// The provider page that is open, if any.
    detail: Option<Entity<History>>,
    focus: FocusHandle,
}

impl UsagePage {
    /// A page over the service's `ports`.
    pub fn new(ports: UsagePorts, mode: Option<Mode>, cx: &mut Context<Self>) -> Self {
        let UsagePorts { feed, actions, history, time } = ports;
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
            cx.background_executor().timer(TICK).await;
            if this.update(cx, |_, cx| cx.notify()).is_err() {
                break;
            }
        })
        .detach();
        Self { feed, actions, history, time, mode, detail: None, focus: cx.focus_handle() }
    }

    /// Opens `provider`'s page.
    pub fn open(&mut self, provider: ProviderKey, window: &mut Window, cx: &mut Context<Self>) {
        let history = cx.new(|_| History::new(provider, Rc::clone(&self.history), self.mode));
        cx.observe(&history, |_, _, cx| cx.notify()).detach();
        self.detail = Some(history);
        window.focus(&self.focus, cx);
        cx.notify();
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

    fn clock(&self) -> (Clock<'_>, jev_usage_core::ipc::Settings) {
        let settings = self.feed.settings();
        (Clock { now: self.time.now(), local: self.time.local(), hour: settings.hour_cycle }, settings)
    }

    /// The warn level, for the header's legend.
    pub fn warn_at(&self) -> u8 {
        u8::try_from((self.feed.settings().warn_bp + 50) / 100).unwrap_or(80)
    }

    /// The header's freshness line.
    pub fn freshness(&self) -> Freshness {
        let Some(snapshot) = self.feed.snapshot() else {
            return Freshness::Nothing;
        };
        let (clock, _) = self.clock();
        let newest = overview::newest_reading_at(&snapshot);
        match newest {
            _ if overview::refreshing(&snapshot) => Freshness::Refreshing,
            Some(at) if overview::all_offline(&snapshot) => Freshness::Offline(clock.time_of_day(at)),
            Some(at) => {
                let (text, old) = copy::freshness(at, &clock);
                Freshness::Read { text, old }
            }
            None => Freshness::Nothing,
        }
    }

    /// The header's legend.
    pub fn header_legend(&self, t: &Waffle) -> Div {
        status::legend(self.warn_at(), t)
    }

    /// The header's freshness line and refresh button.
    pub fn header_status(&self, t: &Waffle) -> Div {
        let actions = Rc::clone(&self.actions);
        status::status(&self.freshness(), move || actions.refresh_all(), t)
    }

    /// The name line as the way into the provider's page: on hover the name underlines and
    /// an arrow slides in (its room is always kept, so nothing shifts).
    fn heading(&self, p: &Provider, t: &Waffle, cx: &mut Context<Self>) -> AnyElement {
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
                    .invisible()
                    .group_hover(group, |style| style.visible())
                    .child(Icon::Arrow.draw(14.0, faint)),
            )
            .on_click(cx.listener(move |this, _, window, cx| this.open(key, window, cx)))
            .into_any_element()
    }

    fn plan_column(&self, p: &Provider, t: &Waffle, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(px(16.0))
            .child(self.heading(p, t, cx))
            .children(p.banner.as_ref().map(|b| banner(p.key, b, &self.actions, t)))
            .child(
                div()
                    .flex()
                    .gap(px(48.0))
                    .children(p.meters.iter().map(|m| meter::stacked(m, meter::Size::Large, t).flex_1()))
                    .children(p.balance.as_ref().map(|b| balance_block(&b.amount, &b.caption, b.low, t))),
            )
    }

    fn other(&self, p: &Provider, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let block = div().flex().flex_col().flex_1().min_w_0().gap(px(8.0)).items_start().child(self.heading(p, t, cx));
        if let Some(b) = &p.balance {
            return block.child(big(&b.amount, "", 64.0, b.low, t)).child(muted_line(&b.caption, t));
        }
        if p.checking {
            return block.child(muted_line(&format!("Checking {}…", p.name), t));
        }
        match &p.banner {
            Some(banner) if !banner.stale => block
                .child(div().text_size(px(14.0)).line_height(px(20.0)).child(banner.notice.text.clone()))
                .children(banner.notice.command.map(|c| command(c, t)))
                .when(banner.retry, |b| b.child(div().mt(px(4.0)).child(retry_button(p.key, &self.actions, t)))),
            Some(b) => block.child(banner(p.key, b, &self.actions, t)),
            None => block.children(p.meters.iter().map(|m| meter::stacked(m, meter::Size::Large, t))),
        }
    }
}

impl Render for UsagePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.mode, window);
        let snapshot = self.feed.snapshot();
        let (clock, settings) = self.clock();
        let page = model::page(snapshot.as_ref(), &settings, &clock);
        if let (Some(history), Page::Shown { plans, others, .. }) = (self.detail.clone(), &page) {
            let key = history.read(cx).provider();
            if let Some(p) = plans.iter().chain(others).find(|p| p.key == key) {
                let column = history.update(cx, |h, cx| {
                    h.sync(&p.history, cx);
                    h.column(&clock, window, cx)
                });
                let back = cx.listener(|this, _, _, cx| this.close(cx));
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
                    .child(detail::page(p, column.into_any_element(), &self.actions, back, &t));
            }
        }
        let body = div().flex().flex_col().gap(px(24.0)).pt(px(56.0)).px(px(72.0)).pb(px(40.0)).child(
            div().text_size(px(14.0)).line_height(px(20.0)).font_weight(FontWeight::SEMIBOLD).child("Usage at a glance"),
        );
        let body = match page {
            Page::Loading => body.child(muted_line("Checking your providers…", &t)),
            Page::Empty => body
                .child(serif("Nothing to watch yet.", 32.0, 36.0))
                .child(muted_line("Every provider is hidden. Turn one on in Settings.", &t)),
            Page::Shown { offline, plans, others, unsupported } => {
                let banner = offline.then(|| {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .text_size(px(13.0))
                        .text_color(t.alert)
                        .child("You're offline. Showing the last readings.")
                        .child(self.retry_all_button(&t))
                });
                let plans_row = div().flex().gap(px(48.0)).children(plans.iter().map(|p| self.plan_column(p, &t, cx)));
                let mut others_grid: Vec<Div> = others.iter().map(|p| self.other(p, &t, cx)).collect();
                if !unsupported.is_empty() {
                    others_grid.push(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .gap(px(4.0))
                            .text_size(px(13.0))
                            .line_height(px(20.0))
                            .text_color(t.muted)
                            .child(div().text_size(px(14.0)).font_weight(FontWeight::SEMIBOLD).child(unsupported.join(", ")))
                            .children(NO_SOURCE.map(|line| div().child(line))),
                    );
                }
                // Four equal columns, whatever is in them.
                while others_grid.len() < 4 {
                    others_grid.push(div().flex_1());
                }
                body.children(banner).child(plans_row).when(!others.is_empty() || !unsupported.is_empty(), |body| {
                    body.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(24.0))
                            .mt(px(32.0))
                            .pt(px(24.0))
                            .border_t_1()
                            .border_color(t.rule)
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .line_height(px(20.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(t.muted)
                                    .child("Other providers"),
                            )
                            .child(div().flex().items_start().gap(px(48.0)).children(others_grid)),
                    )
                })
            }
        };
        div().id("usage").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().child(body)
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
