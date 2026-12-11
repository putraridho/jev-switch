//! The unavailable hatch (additions sheet, 02): thin diagonal lines in the rule colour mean one
//! thing, "you can't use this right now" (a provider on cooldown, a plan window that has run
//! out, a model this session can't reach). Always with words saying why and until when; never
//! alert-coloured, never behind a danger action, never decoration.

use gpui::{canvas, point, Canvas, Hsla, PathBuilder};
use crate::zoom::px;

use crate::geometry::{hatch_lines, pt, Rect};

/// The spacing between hatch lines, square to them.
pub const SPACING: f32 = 6.0;

/// A layer of hatch lines in `rule` that fills its parent; put it first in a `relative()`
/// parent and give the text above it a paper backing so it stays readable.
pub fn hatch(rule: Hsla) -> Canvas<()> {
    canvas(|_, _, _| (), move |bounds, (), window, _| {
        let area = Rect {
            origin: pt(f32::from(bounds.origin.x), f32::from(bounds.origin.y)),
            width: f32::from(bounds.size.width),
            height: f32::from(bounds.size.height),
        };
        let mut path = PathBuilder::stroke(px(1.0));
        for (a, b) in hatch_lines(area, f32::from(px(SPACING))) {
            path.move_to(point(gpui::px(a.x), gpui::px(a.y)));
            path.line_to(point(gpui::px(b.x), gpui::px(b.y)));
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, rule);
        }
    })
}
