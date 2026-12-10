//! Keyboard: the single-key switch and every shortcut, as keycaps.

use gpui::{div, prelude::*, px, AnyElement, Context, Div};
use jev_usage_core::ipc::SettingsPatch;
use waffle::switch::switch;
use waffle::tag::keycap;
use waffle::Waffle;

use super::parts::{panel, Head, Row};
use super::screen::SettingsScreen;
use crate::domain::keys::{single_help, Shortcut, ALWAYS, SINGLE};
use crate::domain::layout::Layout;

/// The shortcuts, one per ruled line: the keys, then what they do.
fn key_list(list: &[Shortcut], dim: bool, l: &Layout, t: &Waffle) -> Div {
    div().flex().flex_col().children(list.iter().map(|shortcut| {
        let keys = div().flex().flex_none().items_center().gap(px(4.0)).w(px(if l.compact() { 84.0 } else { 120.0 })).children(shortcut.keys.iter().map(|key| match key {
            Some(key) => keycap(key, dim, t),
            None => div().text_size(px(12.0)).text_color(t.muted).child("to"),
        }));
        div()
            .flex()
            .items_center()
            .gap(px(16.0))
            .min_h(px(44.0))
            .border_t_1()
            .border_color(t.rule)
            .when(dim, |r| r.opacity(0.45))
            .child(keys)
            .child(div().min_w_0().text_size(px(13.0)).child(shortcut.action))
    }))
}

impl SettingsScreen {
    pub(super) fn keyboard_page(&mut self, l: &Layout, t: &Waffle, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let on = self.current().shortcuts;
        let toggle = switch("single-keys", on, t).on_click(self.saver(move |_| SettingsPatch { shortcuts: Some(!on), ..SettingsPatch::default() }, cx));
        vec![
            panel(
                Head::titled("Single keys").purpose("One key, no Ctrl. Quick, but easy to press by accident."),
                div()
                    .flex()
                    .flex_col()
                    .mb(px(6.0))
                    .child(Row::new("Single-key shortcuts").help(single_help(on)).control(toggle).last(true).render(l, t))
                    .child(key_list(&SINGLE, !on, l, t)),
                l,
                t,
            )
            .into_any_element(),
            panel(
                Head::titled("Always on").purpose("These work whatever the switch above says. Press ? anywhere to see them all."),
                div().mt(px(10.0)).mb(px(6.0)).child(key_list(&ALWAYS, false, l, t)),
                l,
                t,
            )
            .into_any_element(),
        ]
    }
}
