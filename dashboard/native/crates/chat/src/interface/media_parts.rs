//! The small parts media is drawn with, shared by the transcript's pictures, the tray's chips
//! and the preview: the play mark, the play button, the scrubber, the type tag and a picture's
//! hairline frame. Pictures are content: they keep their own colours in either theme, and
//! Flashboard adds only a 1 px rule hairline round them, never a shadow or gradient on top.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{canvas, div, point, prelude::*, rgb, Bounds, Div, Hsla, PathBuilder, Pixels, Window};
use waffle::theme::face;
use waffle::zoom::Borders;
use waffle::{px, Waffle};

/// The play mark's disc: fixed ink so it reads on any frame.
const DISC: u32 = 0x26262a;
/// Its edge and triangle: fixed paper.
const EDGE: u32 = 0xfaf8f4;

fn triangle(size: f32, color: Hsla) -> impl IntoElement {
    canvas(|_, _, _| (), move |bounds, (), window, _| {
        let o = bounds.origin;
        let (w, h) = (size * 0.30, size * 0.38);
        // A triangle pointing right, centred a little right of the middle so it looks centred.
        let (x, y) = (size * 0.5 - w * 0.4, size * 0.5 - h * 0.5);
        let mut p = PathBuilder::fill();
        p.move_to(point(o.x + px(x), o.y + px(y)));
        p.line_to(point(o.x + px(x + w), o.y + px(y + h * 0.5)));
        p.line_to(point(o.x + px(x), o.y + px(y + h)));
        p.close();
        if let Ok(path) = p.build() {
            window.paint_path(path, color);
        }
    })
    .absolute()
    .inset_0()
}

/// The play mark over a picture: a 48 px ink disc with a 1.5 px paper edge (32 on tiles, 22 on
/// chips), centred in its parent, which must be `relative()`.
pub fn play_mark(size: f32) -> Div {
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .relative()
                .flex_none()
                .size(px(size))
                .rounded_full()
                .bg(rgb(DISC))
                .border_w(1.5)
                .border_color(rgb(EDGE))
                .child(triangle(size, rgb(EDGE).into())),
        )
}

/// The play mark's size for a row picture `h` px tall: 48 inside a single picture, 32 on tiles
/// from 60 px, 22 on chips.
pub fn mark_size(h: Option<f32>) -> f32 {
    match h {
        Some(h) if h < 60.0 => 22.0,
        Some(h) if h < 120.0 => 32.0,
        _ => 48.0,
    }
}

/// A video's length on its tile: the bottom-left duration badge.
pub fn duration_badge(text: &str) -> Div {
    div()
        .absolute()
        .left(px(6.0))
        .bottom(px(6.0))
        .px(px(6.0))
        .h(px(18.0))
        .rounded(px(4.0))
        .bg(rgb(DISC))
        .text_color(rgb(EDGE))
        .font_family(face::MONO)
        .text_size(px(11.0))
        .line_height(px(18.0))
        .child(text.to_owned())
}

/// The play or pause button: a `size` px circle, an ink fill (`ink`) or a rule outline.
pub fn play_button(playing: bool, size: f32, ink: bool, t: &Waffle) -> Div {
    let (fill, mark) = if ink { (Some(t.ink), t.paper) } else { (None, t.ink) };
    let base = div().relative().flex().flex_none().items_center().justify_center().gap(px(size * 0.1)).size(px(size)).rounded_full().border_w(1.0);
    let base = match fill {
        Some(fill) => base.bg(fill).border_color(fill),
        None => base.border_color(t.rule),
    };
    if playing {
        base.children((0..2).map(|_| div().w(px(size * 0.09)).h(px(size * 0.34)).rounded(px(1.0)).bg(mark)))
    } else {
        base.child(triangle(size, mark))
    }
}

/// Where the scrubber was last laid out, for turning a click into a position.
pub type Track = Rc<Cell<Bounds<Pixels>>>;

/// The scrubber: a 2 px rule track, the played part in ink, a 10 px knob; `share` is 0 to 1.
/// `track` remembers where it was drawn.
pub fn scrubber(share: f32, track: &Track, t: &Waffle) -> Div {
    let share = share.clamp(0.0, 1.0);
    let seen = Rc::clone(track);
    div()
        .relative()
        .flex_1()
        .min_w(px(40.0))
        .h(px(14.0))
        .child(canvas(move |bounds, _: &mut Window, _| seen.set(bounds), |_, (), _, _| {}).absolute().inset_0())
        .child(div().absolute().left_0().right_0().top(px(6.0)).h(px(2.0)).bg(t.rule))
        .child(div().absolute().left_0().w(gpui::relative(share)).top(px(6.0)).h(px(2.0)).bg(t.ink))
        .child(div().absolute().left(gpui::relative(share)).ml(px(-5.0)).top(px(2.0)).size(px(10.0)).rounded_full().bg(t.ink))
}

/// The share (0 to 1) of `track` that the pointer at `x` is over.
pub fn share_at(track: &Track, x: Pixels) -> f32 {
    let b = track.get();
    let width = f32::from(b.size.width);
    if width <= 0.0 {
        0.0
    } else {
        ((f32::from(x) - f32::from(b.origin.x)) / width).clamp(0.0, 1.0)
    }
}

/// A file's type as a mono tag where a picture would be: `size` px square, a rule outline
/// (alert when `err`), the text in muted.
pub fn tag(text: &str, size: f32, err: bool, t: &Waffle) -> Div {
    let color = if err { t.alert } else { t.muted };
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded(px(if size > 40.0 { 8.0 } else { 4.0 }))
        .border_w(1.0)
        .border_color(if err { t.alert } else { t.rule })
        .bg(t.paper)
        .font_family(face::MONO)
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_size(px((size * 0.28).round().max(9.0)))
        .text_color(color)
        .child(text.to_owned())
}
