//! The notched card (additions sheet, 01): the card's hairline bends round its state mark in
//! the top-left corner, so the state sits in the outline instead of on top of it. One notch
//! per card, only for state; the notch never holds an icon, a number or a second mark.

use gpui::{canvas, div, point, prelude::*, Bounds, Div, Hsla, PathBuilder, Pixels};
use crate::zoom::px;

use crate::geometry::{Notch, Outline, Pt, Segment};

/// The marks' glyphs sit small in their em box; this size fills the 14 px mark box.
const MARK_SIZE: f32 = 15.0;

/// A card with a notched outline in `border` and `mark` (a glyph in `mark_color`, or a drawn
/// shape) sitting in the notch. The caller adds the padding and content; the card draws no border of its own.
pub fn notched_card(mark: impl IntoElement, mark_color: Hsla, border: Hsla) -> Div {
    let notch = Notch::WAFFLE;
    let half = notch.mark / 2.0;
    div()
        .relative()
        .child(
            canvas(|_, _, _| (), move |bounds, (), window, _| {
                if let Some(path) = outline_path(&notch.outline(crate::zoom::unzoomed(f32::from(bounds.size.width)) - 1.0, crate::zoom::unzoomed(f32::from(bounds.size.height)) - 1.0), bounds) {
                    window.paint_path(path, border);
                }
            })
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
        .child(
            div()
                .absolute()
                .top(px(notch.centre - half))
                .left(px(notch.centre - half))
                .size(px(notch.mark))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(MARK_SIZE))
                .line_height(px(notch.mark))
                .text_color(mark_color)
                .child(mark),
        )
}

/// The outline as a 1 px stroke along the middle of the card's edge pixels.
fn outline_path(outline: &Outline, bounds: Bounds<Pixels>) -> Option<gpui::Path> {
    let at = |p: Pt| point(bounds.origin.x + px(p.x + 0.5), bounds.origin.y + px(p.y + 0.5));
    let mut path = PathBuilder::stroke(crate::zoom::hairline(1.0));
    path.move_to(at(outline.start));
    for segment in &outline.segments {
        match *segment {
            Segment::Line(to) => path.line_to(at(to)),
            Segment::Arc { radius, clockwise, to } => {
                path.arc_to(point(px(radius), px(radius)), px(0.0), false, clockwise, at(to));
            }
        }
    }
    path.close();
    path.build().ok()
}
