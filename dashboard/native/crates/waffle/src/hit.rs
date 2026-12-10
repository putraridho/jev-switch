//! No dead zones (additions sheet, 04): a row's hover and click area reaches half the gap to
//! each neighbour, so moving along a list never passes through pixels that belong to nothing.
//! The visual gap and the highlight stay as designed; only the invisible target grows.
//!
//! A list built this way sets no gap of its own: each item is a [`hit_area`] carrying the
//! handlers, with the drawn row inside, and the list's padding shrinks by half a gap so its
//! edges are covered too.
//!
//! [`focusable_hit_area`] also makes it the item's tab stop: keyboard focus rings it (rounded
//! around a pill, inside the edge of a row), and Space or Enter presses it like a click.

use gpui::{div, prelude::*, Div, ElementId, Stateful};
use crate::zoom::px;

use crate::focus::{focusable, Ring};
use crate::theme::Waffle;

/// Which way a list runs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Axis {
    /// Rows stacked top to bottom.
    Vertical,
    /// Pills or chips side by side.
    Horizontal,
}

/// The hit area for one item of a list whose items are drawn `gap` px apart along `axis`: it
/// pads the item by half the gap on both sides and names a hover group (`id`), so the drawn
/// row can highlight with `group_hover`.
pub fn hit_area(id: impl Into<ElementId>, group: &'static str, gap: f32, axis: Axis) -> Stateful<Div> {
    let half = px(gap / 2.0);
    let area = div().id(id.into()).group(group).cursor_pointer();
    match axis {
        Axis::Vertical => area.py(half),
        Axis::Horizontal => area.px(half),
    }
}

/// A [`hit_area`] that is also a tab stop, ringed as its `axis` wants: a row (vertical) gets
/// the ring inside its edge, r 6; a pill (horizontal) gets it outside a paper gap, fully
/// rounded.
pub fn focusable_hit_area(id: impl Into<ElementId>, group: &'static str, gap: f32, axis: Axis, t: &Waffle) -> Stateful<Div> {
    let area = hit_area(id, group, gap, axis);
    match axis {
        Axis::Vertical => focusable(area.rounded(px(6.0)), Ring::inside(t)),
        Axis::Horizontal => focusable(area.rounded_full(), Ring::on_paper(t)),
    }
}
