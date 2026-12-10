//! Providers: which ones Usage shows, where each stands, and the Claude live check.

use gpui::{div, prelude::*, px, AnyElement, Context, FontWeight, SharedString};
use jev_usage_core::ipc::SettingsPatch;
use waffle::button::{small_button, Look};
use waffle::switch::switch;
use waffle::tag::chip;
use waffle::Waffle;

use super::parts::{panel, status, Head, Row};
use super::screen::{Confirm, SettingsEvent, SettingsScreen};
use crate::domain::layout::Layout;
use crate::domain::page::Page;

impl SettingsScreen {
    pub(super) fn providers_page(&mut self, l: &Layout, t: &Waffle, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let rows = self.provider_rows();
        let compact = l.compact();
        let last = rows.len().saturating_sub(1);
        let mut list = div().flex().flex_col();
        for (i, row) in rows.into_iter().enumerate() {
            let key = row.key;
            let label = div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(row.name))
                .children(row.plan.map(|plan| chip(plan, t.muted, t)));
            let meta = div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .min_w_0()
                .child(status(row.health, row.status, t))
                .child(div().min_w_0().truncate().text_color(if row.alarming { t.alert } else { t.muted }).child(row.when));
            let shown = row.shown;
            let toggle = switch(SharedString::from(format!("shown-{key:?}")), shown, t).on_click(self.saver(
                move |s| {
                    let mut hidden = s.hidden_providers.clone();
                    if shown {
                        hidden.push(key);
                    } else {
                        hidden.retain(|k| *k != key);
                    }
                    SettingsPatch { hidden_providers: Some(hidden), ..SettingsPatch::default() }
                },
                cx,
            ));
            let details = (!compact).then(|| {
                small_button(SharedString::from(format!("details-{key:?}")), "Details ›", Look::Text, t)
                    .px(px(6.0))
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(SettingsEvent::OpenProvider(key))))
            });
            list = list.child(
                Row::new(label)
                    .help(row.hint)
                    .meta(meta)
                    .control(div().flex().flex_none().items_center().gap(px(8.0)).children(details).child(toggle))
                    .top(compact)
                    .last(i == last)
                    .render(l, t),
            );
        }
        let actions = std::rc::Rc::clone(&self.actions);
        let check_all = (!compact).then(|| small_button("check-all", "↻ Check all", Look::Default, t).on_click(move |_, _, _| actions.refresh_all()));
        let mut shown = Head::titled("Shown on Usage").purpose("Turn a provider off to hide it from Usage.");
        if let Some(button) = check_all {
            shown = shown.right(button);
        }
        let live = self.current().claude_live_check;
        let live_switch = switch("live-check", live, t).on_click(cx.listener(move |screen, _, _, cx| {
            if live {
                screen.save(SettingsPatch { claude_live_check: Some(false), ..SettingsPatch::default() }, cx);
            } else {
                screen.ask(Confirm::LiveCheck, cx);
            }
        }));
        vec![
            panel(shown, list, l, t).into_any_element(),
            panel(
                Head::titled("Claude live check").purpose("Asks Claude directly instead of only reading its local data."),
                div().child(
                    Row::new("Check Claude live")
                        .help("Uses one small request per check, so a little of your plan. Flashboard asks before turning it on.")
                        .control(live_switch)
                        .last(true)
                        .render(l, t),
                ),
                l,
                t,
            )
            .into_any_element(),
            self.reset(Page::Providers, l, t, cx),
        ]
    }
}
