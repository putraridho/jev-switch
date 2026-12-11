//! Small labels: the chip (a plan, a count, a source) and the key cap.

use gpui::{div, prelude::*, Div, FontWeight, Hsla};
use crate::zoom::Borders;
use crate::zoom::px;

use crate::theme::{face, Waffle};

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

/// A key cap: at least 24 × 24, a rule border two pixels deep at the bottom, DM Mono 12.
pub fn keycap(key: &str, dim: bool, t: &Waffle) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .min_w(px(24.0))
        .h(px(24.0))
        .px(px(7.0))
        .border_w(1.0)
        .border_b_w(2.0)
        .border_color(t.rule)
        .rounded(px(5.0))
        .bg(t.paper)
        .font_family(face::MONO)
        .text_size(px(12.0))
        .text_color(if dim { t.faint } else { t.ink })
        .child(key.to_owned())
}
