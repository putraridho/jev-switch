//! The bottom sheet ("Menu as bottom sheet · compact 360"): at compact, a menu or a picker
//! rises from the window's bottom edge over the scrim. Paper, r 8 8 0 0, pad 8 8 16, a 32 × 4
//! grab handle on top. It rises on `spring-heavy` and never carries past the edge.

use gpui::{deferred, div, prelude::*, relative, AnimationExt, AnyElement, Div, Stateful};
use crate::zoom::px;

use crate::dialog::{scrim_layer, OnScrim};
use crate::motion::Enter;
use crate::theme::Waffle;

/// The grab handle: 32 × 4, r 2, rule, centred, 8 px above what follows.
pub fn grab_handle(t: &Waffle) -> Div {
    div().flex_none().self_center().w(px(32.0)).h(px(4.0)).mb(px(8.0)).rounded(px(2.0)).bg(t.rule)
}

/// A sheet holding `children` over the element it is a child of (which must be `relative`
/// and cover the window), dismissed by pressing the scrim when `on_scrim` is given.
pub fn sheet(id: &'static str, children: impl IntoIterator<Item = AnyElement>, on_scrim: Option<OnScrim>, t: &Waffle) -> impl IntoElement {
    deferred(sheet_layer(id, children, on_scrim, t)).with_priority(10)
}

/// [`sheet`], not yet deferred (for a caller that is already in a deferred layer).
pub fn sheet_layer(id: &'static str, children: impl IntoIterator<Item = AnyElement>, on_scrim: Option<OnScrim>, t: &Waffle) -> Stateful<Div> {
    let enter = Enter::Sheet;
    let panel = div()
        .id(id)
        .absolute()
        .left_0()
        .right_0()
        .bottom_0()
        .flex()
        .flex_col()
        .pt(px(8.0))
        .px(px(8.0))
        .pb(px(16.0))
        .bg(t.paper)
        .text_color(t.ink)
        .rounded_t(px(8.0))
        .occlude()
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(grab_handle(t))
        .children(children)
        // The offset is a share of the window's height, so the sheet starts below the edge.
        .with_animation("sheet-enter", enter.animation(), move |panel, p| panel.bottom(relative(-enter.offset(p, 1.0))));
    scrim_layer(id, panel, on_scrim, t)
}
