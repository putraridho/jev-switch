//! Small labels: the chip (a plan, a count, a source). The key cap is in `keycap`.

use gpui::{div, prelude::*, Div, FontWeight, Hsla};
use crate::zoom::px;

use crate::theme::Waffle;

/// A chip: h 20, r 10, 12 px medium, on the chip fill, in `color`.
pub fn chip(text: impl Into<gpui::SharedString>, color: Hsla, t: &Waffle) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(4.0))
        .h(px(20.0))
        .px(px(7.0))
        .rounded(px(10.0))
        .bg(t.chip)
        .text_color(color)
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .child(text.into())
}
