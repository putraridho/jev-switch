//! Choosing one of a few: the select field that opens a menu, and the menu's rows. A row is
//! the design's picker row: the chosen one has a fill, a bold name and an ink ✓ on the right
//! (no check column on the left). Rows touch, so moving down the list never passes through a
//! strip that belongs to no row.

use gpui::{anchored, deferred, div, prelude::*, px, AnyElement, Div, FontWeight, SharedString, Stateful};

use crate::icon::Icon;
use crate::theme::Waffle;

/// A row's height.
const ROW: f32 = 32.0;

/// The closed field: the value and a chevron, h 32, a faint border, r 6, `width` px wide.
pub fn select_field(id: impl Into<SharedString>, value: &str, width: f32, t: &Waffle) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .w(px(width))
        .h(px(32.0))
        .pl(px(12.0))
        .pr(px(8.0))
        .border_1()
        .border_color(t.faint)
        .rounded(px(6.0))
        .text_size(px(13.0))
        .text_color(t.ink)
        .cursor_pointer()
        .child(div().overflow_hidden().whitespace_nowrap().child(value.to_owned()))
        .child(Icon::Chev.draw(14.0, t.ink))
}

/// One choice: h 32, r 6, 13 px; the chosen one filled, bold and ticked.
pub fn menu_row(id: impl Into<SharedString>, label: &str, chosen: bool, t: &Waffle) -> Stateful<Div> {
    let hover = t.hover;
    div()
        .id(id.into())
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .h(px(ROW))
        .px(px(10.0))
        .rounded(px(6.0))
        .text_size(px(13.0))
        .text_color(t.ink)
        .cursor_pointer()
        .when(chosen, |row| row.bg(t.selected).font_weight(FontWeight::SEMIBOLD))
        .when(!chosen, |row| row.hover(move |style| style.bg(hover)))
        .child(label.to_owned())
        .when(chosen, |row| row.child(Icon::Check.draw(14.0, t.ink)))
}

/// The open menu, drawn above everything under the field it belongs to: paper, a rule border,
/// r 8, pad 4, at least `width` wide. Flat: no shadow.
pub fn menu(rows: impl IntoIterator<Item = AnyElement>, width: f32, t: &Waffle) -> impl IntoElement {
    deferred(
        anchored().snap_to_window_with_margin(px(8.0)).child(
            div()
                .mt(px(4.0))
                .min_w(px(width))
                .flex()
                .flex_col()
                .p(px(4.0))
                .bg(t.paper)
                .border_1()
                .border_color(t.rule)
                .rounded(px(8.0))
                .children(rows),
        ),
    )
    .with_priority(1)
}
