//! A provider's page ("Provider detail · wide"): back, the name in serif with the plan, the
//! live meters on the left, and the history on the right: the meter choice, the range pills,
//! the chart (or why there is none) and where the numbers come from.

use std::rc::Rc;

use gpui::{div, prelude::*, AnyElement, Context, Div, FontWeight, SharedString, Window};
use waffle::zoom::Borders;
use waffle::px;
use jev_usage_core::ipc::{CommandError, HistoryQuery, HistoryRange, HistorySeries, ProviderKey};
use jev_usage_core::meter::MeterId;
use waffle::button::{outline_icon_button, pill, small_button, Look};
use waffle::icon::Icon;
use waffle::menu::{menu, menu_row, select_field};
use waffle::text::serif;
use waffle::{Mode, Waffle};

use super::chart::chart;
use super::meter::{self, MeterLook};
use super::parts::{banner, balance_block, copying_button, muted_line, plan_tag};
use crate::application::ports::{UsageActions, UsageHistory};
use crate::domain::copy::{self, Clock, HistoryAsk};
use crate::domain::history::{self, Ask, RANGES};
use crate::domain::model::{HistoryMeter, Provider};
use crate::domain::sizes::{DetailLayout, DetailSizes};


/// What the history shows.
#[derive(Clone, Debug)]
enum Loaded {
    Loading,
    Failed(CommandError),
    Ready(HistorySeries),
}

/// The history column's state: the range and meter chosen, and the last answer. Lives as long
/// as the provider's page is open, so leaving the page forgets the choice.
pub struct History {
    provider: ProviderKey,
    source: Rc<dyn UsageHistory>,
    mode: Option<Mode>,
    meters: Vec<HistoryMeter>,
    chosen: Option<MeterId>,
    range: HistoryRange,
    menu_open: bool,
    /// What the shown answer (or the one on its way) was asked for; only its answer is kept,
    /// so a slow reply for another range or meter is dropped.
    asked: Option<(MeterId, HistoryRange, u64)>,
    asks: u64,
    loaded: Loaded,
}

impl History {
    /// The history of `provider`'s meters, from `source`.
    pub fn new(provider: ProviderKey, source: Rc<dyn UsageHistory>, mode: Option<Mode>) -> Self {
        Self {
            provider,
            source,
            mode,
            meters: Vec::new(),
            chosen: None,
            range: HistoryRange::Day,
            menu_open: false,
            asked: None,
            asks: 0,
            loaded: Loaded::Loading,
        }
    }

    /// Which provider this is.
    pub fn provider(&self) -> ProviderKey {
        self.provider
    }

    /// Closes the meter menu; `false` when it was not open (so Escape can leave the page).
    pub fn close_menu(&mut self, cx: &mut Context<Self>) -> bool {
        let was_open = std::mem::take(&mut self.menu_open);
        if was_open {
            cx.notify();
        }
        was_open
    }

    fn meter(&self) -> Option<&HistoryMeter> {
        self.chosen.as_ref().and_then(|id| self.meters.iter().find(|m| &m.id == id)).or_else(|| self.meters.first())
    }

    /// Takes the provider's current meters (they come and go with its readings) and asks for
    /// the chosen one's history when the question changed.
    pub fn sync(&mut self, meters: &[HistoryMeter], cx: &mut Context<Self>) {
        if self.meters != meters {
            self.meters = meters.to_vec();
        }
        let wanted = self.meter().map(|m| (m.id.clone(), self.range));
        let current = self.asked.as_ref().map(|(id, range, _)| (id.clone(), *range));
        if wanted.is_some() && wanted != current {
            self.load(cx);
        }
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let Some(meter) = self.meter().map(|m| m.id.clone()) else {
            return;
        };
        self.asks = self.asks.wrapping_add(1);
        let ask = (meter.clone(), self.range, self.asks);
        self.asked = Some(ask.clone());
        self.loaded = Loaded::Loading;
        let answer = self.source.history(HistoryQuery { provider: self.provider, meter_id: meter, range: self.range });
        cx.spawn(async move |this, cx| {
            let result = answer.await;
            this.update(cx, |history, cx| {
                if history.asked.as_ref() == Some(&ask) {
                    history.loaded = match result {
                        Ok(series) => Loaded::Ready(series),
                        Err(error) => Loaded::Failed(error),
                    };
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn controls(&self, sizes: &DetailSizes, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let width = sizes.field;
        let meter_name = self.meter().map(|m| m.name.clone()).unwrap_or_default();
        let field = (self.meters.len() > 1).then(|| {
            let rows: Vec<AnyElement> = self
                .meters
                .iter()
                .map(|m| {
                    let id = m.id.clone();
                    let chosen = self.meter().is_some_and(|c| c.id == m.id);
                    menu_row(SharedString::from(format!("meter-{}", m.name)), &m.name, chosen, t)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.chosen = Some(id.clone());
                            this.menu_open = false;
                            cx.notify();
                        }))
                        .into_any_element()
                })
                .collect();
            div()
                .relative()
                .child(select_field("meter", &meter_name, width, t).on_click(cx.listener(|this, _, _, cx| {
                    this.menu_open = !this.menu_open;
                    cx.notify();
                })))
                .when(self.menu_open, |field| {
                    field.child(menu(rows, width, t)).on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        this.menu_open = false;
                        cx.notify();
                    }))
                })
        });
        let title = div().text_size(px(14.0)).line_height(px(20.0)).font_weight(FontWeight::SEMIBOLD).child("History");
        let pills = div().flex().gap(px(4.0)).children(RANGES.map(|range| {
            pill(SharedString::from(history::range_name(range)), history::range_name(range), range == self.range, t).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.range = range;
                    cx.notify();
                }),
            )
        }));
        let row = || div().flex().flex_wrap().items_center().justify_between().gap(px(8.0)).min_h(px(32.0));
        match sizes.layout {
            // Wide: the field beside the title, the pills under it.
            DetailLayout::Beside => div().flex().flex_col().gap(px(16.0)).child(row().child(title).children(field)).child(pills),
            // Narrower: the title alone, then the field (labelled at medium) and the pills.
            DetailLayout::Below | DetailLayout::Compact => {
                let labelled = sizes.layout == DetailLayout::Below;
                let field = field.map(|field| {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .when(labelled, |f| f.child(div().text_size(px(13.0)).font_weight(FontWeight::MEDIUM).text_color(t.muted).child("Meter")))
                        .child(field)
                });
                div().flex().flex_col().gap(px(16.0)).child(title).child(row().children(field).child(pills))
            }
        }
    }

    fn plot(&self, clock: &Clock<'_>, sizes: &DetailSizes, where_: &str, t: &Waffle, cx: &mut Context<Self>) -> AnyElement {
        let height = sizes.chart;
        let Some(meter) = self.meter() else {
            return muted_line("No history for this provider yet.", t).into_any_element();
        };
        match &self.loaded {
            Loaded::Loading => {
                div().h(px(height)).flex().items_center().child(muted_line("Loading history…", t)).into_any_element()
            }
            Loaded::Failed(error) => {
                let ask = HistoryAsk { provider: self.provider, meter: &meter.name, range: history::range_name(self.range) };
                let words = copy::history_failure(*error, where_, ask);
                div()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .gap(px(8.0))
                    .h(px(200.0))
                    .px(px(if sizes.layout == DetailLayout::Compact { 20.0 } else { 24.0 }))
                    .border_w(1.0)
                    .border_dashed()
                    .border_color(t.rule)
                    .rounded(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.alert)
                            .child("✗")
                            .child(words.title),
                    )
                    .child(muted_line(&words.body, t).max_w(px(440.0)))
                    .child(
                        div()
                            .flex()
                            .gap(px(8.0))
                            .mt(px(4.0))
                            .child(small_button("history-retry", "Retry", Look::Outline, t).on_click(cx.listener(|this, _, _, cx| this.load(cx))))
                            .child(copying_button("history-copy", "Copy details", None, Look::Text, words.details, t).h(px(28.0)).px(px(12.0))),
                    )
                    .into_any_element()
            }
            Loaded::Ready(series) if series.points.is_empty() => div()
                .h(px(height))
                .flex()
                .flex_col()
                .justify_center()
                .gap(px(4.0))
                .child(div().text_size(px(14.0)).font_weight(FontWeight::SEMIBOLD).child("No history in this range yet."))
                .child(muted_line("It fills in as Flashboard reads this provider.", t))
                .into_any_element(),
            Loaded::Ready(series) => {
                let ask = Ask { levels: meter.levels, currency: meter.currency, range: self.range, narrow: sizes.narrow };
                chart(history::chart(series, ask, clock), height, t).into_any_element()
            }
        }
    }

    /// The column at `sizes`, at the time `clock` tells.
    pub fn column(&self, clock: &Clock<'_>, sizes: &DetailSizes, window: &Window, cx: &mut Context<Self>) -> Div {
        let t = Waffle::for_window(self.mode, window);
        let where_ = if sizes.layout == DetailLayout::Beside { "on the left" } else { "above" };
        let column = div().flex().flex_col().min_w_0().gap(px(16.0)).border_color(t.rule);
        let column = match sizes.layout {
            DetailLayout::Beside => column.flex_1().pl(px(32.0)).border_l_w(1.0),
            DetailLayout::Below => column.mt(px(8.0)).pt(px(24.0)).border_t_w(1.0),
            DetailLayout::Compact => column.pt(px(20.0)).border_t_w(1.0),
        };
        column
            .child(self.controls(sizes, &t, cx))
            .child(self.plot(clock, sizes, where_, &t, cx))
            .child(muted_line(copy::source_line(self.provider), &t))
    }
}

/// The page around the history: back and the name (in the header when compact), the live
/// readings, then the history column.
pub struct Parts<'a> {
    /// The provider.
    pub provider: &'a Provider,
    /// The history column.
    pub history: AnyElement,
    /// The freshness line (shown on the page when compact).
    pub freshness: AnyElement,
    /// Refreshing and retrying.
    pub actions: &'a Rc<dyn UsageActions>,
}

/// Lays the page out at `sizes`; `on_back` leaves it.
pub fn page(
    parts: Parts<'_>,
    sizes: &DetailSizes,
    on_back: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    t: &Waffle,
) -> Div {
    let Parts { provider: p, history, freshness, actions } = parts;
    let look = MeterLook::detail(sizes);
    let banner = p.banner.as_ref().map(|b| banner(p.key, b, None, actions, t));
    let balance = p.balance.as_ref().map(|b| balance_block(&b.amount, &b.caption, b.low, 64.0, t));
    let body = div().flex().flex_col().pt(px(sizes.top)).px(px(sizes.pad)).pb(px(if sizes.layout == DetailLayout::Compact { 24.0 } else { 40.0 }));
    let title = || {
        let (size, line) = sizes.title;
        div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(outline_icon_button("back", Icon::Back, t).on_click(on_back))
            .child(serif(p.name, size, line))
            .children(p.plan.as_ref().map(|plan| plan_tag(plan, t)))
    };
    match sizes.layout {
        DetailLayout::Beside => {
            let readings = div()
                .flex()
                .flex_col()
                .flex_none()
                .w(px(396.0))
                .gap(px(24.0))
                .children(banner)
                .when(!p.meters.is_empty(), |col| col.child(div().grid().grid_cols(2).gap(px(24.0)).children(p.meters.iter().map(|m| meter::meter(m, look, t)))))
                .children(balance);
            body.gap(px(32.0)).child(title()).child(div().flex().items_start().gap(px(48.0)).child(readings).child(history))
        }
        DetailLayout::Below => body
            .gap(px(24.0))
            .child(title())
            .children(banner)
            .when(!p.meters.is_empty(), |col| col.child(div().grid().grid_cols(2).gap(px(48.0)).children(p.meters.iter().map(|m| meter::meter(m, look, t)))))
            .children(balance)
            .child(history),
        // The side panel has no room for the way back, so the compact page keeps its own.
        DetailLayout::Compact => body
            .gap(px(24.0))
            .child(title())
            .child(freshness)
            .children(banner)
            .children(p.meters.iter().map(|m| meter::meter(m, look, t)))
            .children(balance)
            .child(history),
    }
}
