//! No dead zones (additions sheet, 04): a row's hover and click area reaches half the gap to
//! each neighbour, so moving along a list never passes through pixels that belong to nothing.
//! The visual gap and the highlight stay as designed; only the invisible target grows.
//!
//! A list built this way sets no gap of its own: each item is a [`hit_area`] carrying the
//! handlers, with the drawn row inside, and the list's padding shrinks by half a gap so its
//! edges are covered too.

use gpui::{div, prelude::*, px, Div, ElementId, Stateful};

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
