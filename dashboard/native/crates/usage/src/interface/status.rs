//! The Usage page's parts of the window header: the warning-mark legend after the brand, and
//! the freshness line and the refresh button before the nav.

use gpui::{div, prelude::*, AnyElement, Div, FontWeight};
use waffle::px;
use waffle::button::{disabled_icon_button, icon_button};
use waffle::tooltip::Tipped as _;
use waffle::icon::Icon;
use waffle::Waffle;

/// What the freshness line says.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Freshness {
    /// Nothing read yet.
    Nothing,
    /// A fetch is running.
    Refreshing,
    /// Every read provider is offline: when it last checked.
    Offline(String),
    /// "Updated 1 min ago", or "Last good read 2h 05m ago" when old.
    Read {
        /// The words.
        text: String,
        /// Past five minutes: the stale colour and a clock.
        old: bool,
    },
}

/// "◀ 80% warning mark": the legend for the triangles beside each waffle.
pub fn legend(warn_at: u8, t: &Waffle) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .text_size(px(13.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(t.muted)
        .whitespace_nowrap()
        // The icon's triangle is 10 × 12 at 16; its box's 3 px sides are trimmed.
        .child(div().mx(px(-3.0)).child(Icon::Mark.draw(16.0, t.muted)))
        .child(format!("{warn_at}% warning mark"))
}

/// The warning mark alone, for a medium header (the legend's words would crowd it).
pub fn mark(t: &Waffle) -> Div {
    div().flex().items_center().justify_center().size(px(24.0)).child(Icon::Mark.draw(16.0, t.muted))
}

/// The freshness line ("Updated 1 min ago", "Refreshing…", the stale and offline lines).
pub fn freshness(freshness: &Freshness, t: &Waffle) -> Div {
    let line = div().flex().items_center().gap(px(6.0)).text_size(px(13.0)).whitespace_nowrap();
    match freshness {
        Freshness::Nothing => line,
        Freshness::Refreshing => line.text_color(t.muted).child(Icon::Spin.draw(14.0, t.muted)).child("Refreshing…"),
        Freshness::Offline(at) => line.text_color(t.stale).child(format!("Offline · last checked {at}")),
        Freshness::Read { text, old: false } => line.text_color(t.muted).child(text.clone()),
        Freshness::Read { text, old: true } => line.text_color(t.stale).child(Icon::Clock.draw(14.0, t.stale)).child(text.clone()),
    }
}

/// The refresh button; `on_refresh` runs on a click. Its tip names it and its key, R; while a
/// refresh runs it can't be pressed.
pub fn refresh(on_refresh: impl Fn() + 'static, running: bool, t: &Waffle) -> AnyElement {
    if running {
        return disabled_icon_button("refresh", Icon::Refresh, t).into_any_element();
    }
    icon_button("refresh", Icon::Refresh, t).tip("Refresh  R").on_click(move |_, _, _| on_refresh()).into_any_element()
}
