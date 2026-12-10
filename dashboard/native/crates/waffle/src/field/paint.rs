//! What the one-line field and the text area paint alike: the text runs (the composing text
//! underlined), the caret and the selection.

use std::ops::Range;

use gpui::{fill, point, size, Bounds, Font, Hsla, PaintQuad, Pixels, Point, TextRun, UnderlineStyle};
use crate::zoom::px;

use crate::theme::Waffle;

/// The runs for `len` bytes of text in `font` and `color`, the `marked` part (what an input
/// method is composing) underlined.
pub(crate) fn runs(len: usize, marked: Option<Range<usize>>, color: Hsla, font: Font) -> Vec<TextRun> {
    let run = TextRun { len, font, color, background_color: None, underline: None, strikethrough: None };
    match marked {
        Some(marked) if marked.end <= len => [
            TextRun { len: marked.start, ..run.clone() },
            TextRun {
                len: marked.end - marked.start,
                underline: Some(UnderlineStyle { color: Some(color), thickness: px(1.0), wavy: false }),
                ..run.clone()
            },
            TextRun { len: len - marked.end, ..run },
        ]
        .into_iter()
        .filter(|r| r.len > 0)
        .collect(),
        _ => vec![run],
    }
}

/// The caret: 1 px of ink at `at` (a row's top left), 2 px short of the row at each end.
pub(crate) fn caret(at: Point<Pixels>, row: Pixels, t: &Waffle) -> PaintQuad {
    fill(Bounds::new(point(at.x, at.y + px(2.0)), size(px(1.0), row - px(4.0))), t.ink)
}

/// A selected stretch of a row.
pub(crate) fn selection(bounds: Bounds<Pixels>, t: &Waffle) -> PaintQuad {
    fill(bounds, t.ink.opacity(0.16))
}
