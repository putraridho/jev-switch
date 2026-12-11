//! Small pieces the views share: the viewed dot, the caps label, counts.

use gpui::{div, prelude::*, Div, Hsla, SharedString};
use waffle::zoom::Borders;
use waffle::px;
use waffle::text::{mono, tracked};
use waffle::Waffle;

use crate::domain::words;

/// A viewed mark: solid in ink when viewed, a hollow ring when not (the waffle's own marks).
pub fn dot(filled: bool, size: f32, t: &Waffle) -> Div {
    let dot = div().flex_none().size(px(size)).rounded_full();
    if filled {
        dot.bg(t.ink)
    } else {
        dot.border_w(1.0).border_color(t.empty_dot)
    }
}

/// A caps label of the sheet: 11 px, tracked 0.1 em, faint.
pub fn caps(text: &str, t: &Waffle) -> Div {
    tracked(text, 11.0, 1.1, t.faint)
}

/// "+85 −13" in DM Mono 12: added in the added colour, removed in alert; a side that is zero
/// is left out. Nothing for a binary file.
pub fn counts(added: u32, removed: u32, t: &Waffle) -> Div {
    let side = |text: String, color: Hsla| mono(text, 12.0, color);
    let row = div().flex().flex_none().gap(px(6.0));
    let row = if added > 0 || removed == 0 { row.child(side(words::plus(added), t.added)) } else { row };
    if removed > 0 {
        row.child(side(words::minus(removed), t.alert))
    } else {
        row
    }
}

/// A heading's text as a shared string.
pub fn shared(text: impl Into<SharedString>) -> SharedString {
    text.into()
}

/// A count of comments: a small speech box in ink, then the number in DM Mono 11.
pub fn bubble(count: usize, t: &Waffle) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(4.0))
        .text_size(px(11.0))
        .text_color(t.ink)
        .font_family(waffle::face::MONO)
        .child(div().w(px(11.0)).h(px(9.0)).rounded(px(2.0)).border_w(1.5).border_color(t.ink))
        .child(SharedString::from(count.to_string()))
}
