//! The segmented control: a chip track with one paper segment chosen (zoom, clock, filters).
//! Each segment is a tab stop; Space or Enter chooses the focused one.

use std::rc::Rc;

use gpui::{div, prelude::*, App, Div, FontWeight, SharedString, Window};
use crate::zoom::Borders;
use crate::zoom::px;

use crate::focus::{focusable, Ring, Tints};
use crate::theme::{face, Waffle};

/// Picks the segment at an index.
pub type Choose = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// How a segmented control is drawn.
#[derive(Clone, Copy, Debug, Default)]
pub struct SegLook {
    /// Its height (32 by default).
    pub height: Option<f32>,
    /// The labels in DM Mono.
    pub mono: bool,
    /// Fills its row, the segments sharing the width.
    pub full: bool,
}

/// Segments labelled `items`, `chosen` on paper; pressing one calls `choose` with its index.
pub fn seg(id: &str, items: &[&str], chosen: usize, look: SegLook, choose: Choose, t: &Waffle) -> Div {
    let height = look.height.unwrap_or(32.0);
    let pressed = Tints::of(t).pressed;
    // The track shows through a segment that isn't chosen, so the ring's gap is the track's.
    let ring = Ring::on(t.chip, t.ink);
    div()
        .flex()
        .flex_none()
        .gap(px(2.0))
        .p(px(2.0))
        .rounded(px(8.0))
        .bg(t.chip)
        .when(look.full, |s| s.w_full())
        .children(items.iter().enumerate().map(|(index, label)| {
            let on = index == chosen;
            let choose = Rc::clone(&choose);
            focusable(div().id(SharedString::from(format!("{id}-{index}"))), ring)
                .flex()
                .items_center()
                .justify_center()
                .h(px(height - 4.0))
                .px(px(11.0))
                .rounded(px(6.0))
                .text_size(px(13.0))
                .whitespace_nowrap()
                .cursor_pointer()
                .when(look.full, |s| s.flex_1())
                .when(look.mono, |s| s.font_family(face::MONO))
                .when(on, |s| s.bg(t.paper).text_color(t.ink).font_weight(FontWeight::SEMIBOLD).border_w(1.0).border_color(t.rule))
                .when(!on, |s| s.text_color(t.muted).hover(|s| s.text_color(t.ink)).active(move |s| s.text_color(t.ink).bg(pressed)))
                .on_click(move |_, window, cx| choose(index, window, cx))
                .child((*label).to_owned())
        }))
}
