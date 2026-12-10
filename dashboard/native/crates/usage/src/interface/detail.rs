//! A provider's page ("Provider detail · wide"): back, the name in serif with the plan, the
//! live meters on the left, and the history on the right: the meter choice, the range pills,
//! the chart (or why there is none) and where the numbers come from.

use std::rc::Rc;

use gpui::{div, prelude::*, px, AnyElement, Context, Div, FontWeight, SharedString, Window};
use jev_usage_core::ipc::{CommandError, HistoryQuery, HistoryRange, HistorySeries, ProviderKey};
use jev_usage_core::meter::MeterId;
use waffle::button::{outline_icon_button, pill, small_button, Look};
use waffle::icon::Icon;
use waffle::menu::{menu, menu_row, select_field};
use waffle::text::serif;
use waffle::{Mode, Waffle};

use super::chart::chart;
use super::meter::{self, Size};
use super::parts::{banner, balance_block, copy_button, muted_line, plan_tag};
use crate::application::ports::{UsageActions, UsageHistory};
use crate::domain::copy::{self, Clock, HistoryAsk};
use crate::domain::history::{self, Ask, RANGES};
use crate::domain::model::{HistoryMeter, Provider};

/// The chart's height and the meter field's width ("Provider detail · wide").
const CHART_HEIGHT: f32 = 240.0;
const FIELD_WIDTH: f32 = 112.0;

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

    fn controls(&self, t: &Waffle, cx: &mut Context<Self>) -> Div {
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
                .child(select_field("meter", &meter_name, FIELD_WIDTH, t).on_click(cx.listener(|this, _, _, cx| {
                    this.menu_open = !this.menu_open;
                    cx.notify();
                })))
                .when(self.menu_open, |field| {
                    field.child(menu(rows, FIELD_WIDTH, t)).on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        this.menu_open = false;
                        cx.notify();
                    }))
                })
        });
        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .min_h(px(32.0))
                    .child(div().text_size(px(14.0)).line_height(px(20.0)).font_weight(FontWeight::SEMIBOLD).child("History"))
                    .children(field),
            )
            .child(div().flex().gap(px(4.0)).children(RANGES.map(|range| {
                pill(SharedString::from(history::range_name(range)), history::range_name(range), range == self.range, t).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.range = range;
                        cx.notify();
                    }),
                )
            })))
    }

    fn plot(&self, clock: &Clock<'_>, t: &Waffle, cx: &mut Context<Self>) -> AnyElement {
        let Some(meter) = self.meter() else {
            return muted_line("No history for this provider yet.", t).into_any_element();
        };
        match &self.loaded {
            Loaded::Loading => {
                div().h(px(CHART_HEIGHT)).flex().items_center().child(muted_line("Loading history…", t)).into_any_element()
            }
            Loaded::Failed(error) => {
                let ask = HistoryAsk { provider: self.provider, meter: &meter.name, range: history::range_name(self.range) };
                let words = copy::history_failure(*error, "on the left", ask);
                div()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .gap(px(8.0))
                    .h(px(200.0))
                    .px(px(24.0))
                    .border_1()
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
                            .child(copy_button(small_button("history-copy", "Copy details", Look::Text, t), words.details)),
                    )
                    .into_any_element()
            }
            Loaded::Ready(series) if series.points.is_empty() => div()
                .h(px(CHART_HEIGHT))
                .flex()
                .flex_col()
                .justify_center()
                .gap(px(4.0))
                .child(div().text_size(px(14.0)).font_weight(FontWeight::SEMIBOLD).child("No history in this range yet."))
                .child(muted_line("It fills in as Flashboard reads this provider.", t))
                .into_any_element(),
            Loaded::Ready(series) => {
                let ask = Ask { levels: meter.levels, currency: meter.currency, range: self.range, narrow: false };
                chart(history::chart(series, ask, clock), CHART_HEIGHT, t).into_any_element()
            }
        }
    }

    /// The column, at the time `clock` tells.
    pub fn column(&self, clock: &Clock<'_>, window: &Window, cx: &mut Context<Self>) -> Div {
        let t = Waffle::for_window(self.mode, window);
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(px(16.0))
            .pl(px(32.0))
            .border_l_1()
            .border_color(t.rule)
            .child(self.controls(&t, cx))
            .child(self.plot(clock, &t, cx))
            .child(muted_line(copy::source_line(self.provider), &t))
    }
}

/// The page around the history: back and the name, the live readings, then the column.
pub fn page(
    p: &Provider,
    history_column: AnyElement,
    actions: &Rc<dyn UsageActions>,
    on_back: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    t: &Waffle,
) -> Div {
    let readings = div()
        .flex()
        .flex_col()
        .flex_none()
        .w(px(396.0))
        .gap(px(24.0))
        .children(p.banner.as_ref().map(|b| banner(p.key, b, actions, t)))
        .when(!p.meters.is_empty(), |col| {
            col.child(div().flex().gap(px(24.0)).children(p.meters.iter().map(|m| meter::stacked(m, Size::Stack, t).flex_1())))
        })
        .children(p.balance.as_ref().map(|b| balance_block(&b.amount, &b.caption, b.low, t)));
    div()
        .flex()
        .flex_col()
        .gap(px(32.0))
        .pt(px(40.0))
        .px(px(48.0))
        .pb(px(40.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(outline_icon_button("back", Icon::Back, t).on_click(on_back))
                .child(serif(p.name, 48.0, 56.0))
                .children(p.plan.as_ref().map(|plan| plan_tag(plan, t))),
        )
        .child(div().flex().items_start().gap(px(48.0)).child(readings).child(history_column))
}
