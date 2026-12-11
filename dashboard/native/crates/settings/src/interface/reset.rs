//! A page's reset zone and the question it asks first.

use gpui::{div, prelude::*, AnyElement, Context, FontWeight};
use waffle::px;
use jev_usage_core::ipc::Settings;
use waffle::Waffle;

use super::parts::{reset_button, reset_zone};
use super::screen::{Confirm, SettingsScreen};
use crate::domain::layout::Layout;
use crate::domain::page::Page;
use crate::domain::reset::{area, changes, untouched, what};

pub use crate::domain::reset::patch;

/// The dialog's button: "Reset limits & alerts".
pub fn action(page: Page) -> &'static str {
    match page {
        Page::Providers => "Reset providers",
        Page::Limits => "Reset limits & alerts",
        Page::Appearance => "Reset appearance",
        Page::Startup => "Reset startup & tray",
        _ => "Reset",
    }
}

/// The dialog's title and body: each setting that moves, struck through, then its default.
pub fn question(page: Page, now: &Settings, t: &Waffle) -> (String, AnyElement) {
    let list = changes(page, now);
    let title = format!("Reset {}?", area(page));
    let mut body = div().flex().flex_col().gap(px(10.0));
    if list.is_empty() {
        body = body.child("Everything here is already at its default.");
    } else {
        let mut table = div().flex().flex_col().gap(px(6.0)).py(px(10.0)).px(px(12.0)).rounded(px(8.0)).bg(t.desk).text_size(px(13.0)).text_color(t.ink);
        for change in list {
            table = table.child(
                div()
                    .flex()
                    .gap(px(10.0))
                    .child(div().flex_1().child(change.what))
                    .child(div().text_color(t.muted).line_through().child(change.from))
                    .child(div().text_color(t.muted).child("→"))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(change.to)),
            );
        }
        body = body.child("These go back to their defaults:").child(table);
    }
    (title, body.child(untouched(page)).into_any_element())
}

impl SettingsScreen {
    /// The dashed zone at the end of `page`.
    pub(super) fn reset(&self, page: Page, l: &Layout, t: &Waffle, cx: &mut Context<Self>) -> AnyElement {
        let button = reset_button("settings-reset", l, t).on_click(cx.listener(move |screen, _, _, cx| screen.ask(Confirm::Reset(page), cx)));
        reset_zone(area(page), what(page), button, l, t).into_any_element()
    }
}
