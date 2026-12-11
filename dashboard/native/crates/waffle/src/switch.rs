//! The Waffle switch: 40 × 24, r 12. On: an ink track with an 18 px paper knob at the right.
//! Off: a faint 1.5 px ring with a 15 px faint knob at the left. Under the pointer an on
//! track lightens (ink-hover) and an off one takes the hover tint; Tab reaches it and Space
//! flips it, with the focus ring outside a paper gap.

use gpui::{div, prelude::*, Div, SharedString, Stateful};
use crate::zoom::px;

use crate::focus::{focusable, Ring, Tints};
use crate::theme::Waffle;

/// The track's size.
const WIDTH: f32 = 40.0;
const HEIGHT: f32 = 24.0;
/// The ring, and the space between it and the knob.
const RING: f32 = 1.5;

/// A switch showing `on`; the caller adds what a press does.
pub fn switch(id: impl Into<SharedString>, on: bool, t: &Waffle) -> Stateful<Div> {
    let tints = Tints::of(t);
    let (hover, pressed) = if on { (tints.ink_hover, tints.ink_pressed) } else { (tints.hover, tints.pressed) };
    focusable(track(id, on, t), Ring::on_paper(t))
        .cursor_pointer()
        .hover(move |style| if on { style.bg(hover).border_color(hover) } else { style.bg(hover) })
        .active(move |style| if on { style.bg(pressed).border_color(pressed) } else { style.bg(pressed) })
}

/// A switch that can't be flipped now: drawn at 40% and out of the tab order; the caller adds
/// no click.
pub fn disabled_switch(id: impl Into<SharedString>, on: bool, t: &Waffle) -> Stateful<Div> {
    track(id, on, t).opacity(0.4)
}

/// The track and knob showing `on`, without states.
fn track(id: impl Into<SharedString>, on: bool, t: &Waffle) -> Stateful<Div> {
    let (track, ring, knob, knob_size) = if on { (t.ink, t.ink, t.paper, 18.0) } else { (gpui::transparent_black(), t.faint, t.faint, 15.0) };
    div()
        .id(id.into())
        .flex()
        .flex_none()
        .items_center()
        .when(on, |s| s.justify_end())
        .w(px(WIDTH))
        .h(px(HEIGHT))
        .px(px(RING))
        .rounded(px(HEIGHT / 2.0))
        .border(px(RING))
        .border_color(ring)
        .bg(track)
        .child(div().size(px(knob_size)).rounded(px(knob_size / 2.0)).bg(knob))
}
