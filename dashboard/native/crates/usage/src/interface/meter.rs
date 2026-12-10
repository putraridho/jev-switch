//! A window meter: the window's name (with "Near limit" when raised), the waffle, then the big
//! number and its quiet line. The waffle is one canvas: 100 dots at a 24 px pitch (r 8, rings
//! of 1.5 px) and the level triangles at the right.

use gpui::{canvas, div, point, prelude::*, px, Bounds, Div, FontWeight, Hsla, PathBuilder, Pixels};
use waffle::icon::Icon;
use waffle::text::serif;
use waffle::Waffle as Tokens;

use crate::domain::model::{Meter, Tone};
use crate::domain::waffle::{Cell, Marker, Waffle, SIDE};

/// The design's pitch for a large meter.
pub const PITCH: f32 = 24.0;

/// The waffle at `pitch` px per dot.
pub fn waffle(meter: Waffle, pitch: f32, t: &Tokens) -> impl IntoElement {
    let scale = pitch / PITCH;
    let colors = (t.ink, t.crit, t.faint, t.rule, t.muted, t.alert);
    canvas(|_, _, _| (), move |bounds, (), window, _| paint(meter, scale, colors, bounds, window))
        .w(px(256.0 * scale))
        .h(px(240.0 * scale))
        .flex_none()
}

fn paint(meter: Waffle, scale: f32, colors: (Hsla, Hsla, Hsla, Hsla, Hsla, Hsla), bounds: Bounds<Pixels>, window: &mut gpui::Window) {
    let (ink, crit, faint, rule, muted, alert) = colors;
    let at = |x: f32, y: f32| point(bounds.origin.x + px(x * scale), bounds.origin.y + px(y * scale));
    // Hairlines stay at least 1 device px when the grid is drawn small.
    let stroke = (1.5_f32).max(1.0 / scale);
    let ring = 8.0 - stroke / 2.0;
    let circle = |path: &mut PathBuilder, cx: f32, cy: f32, r: f32| {
        path.move_to(at(cx + r, cy));
        path.arc_to(point(px(r * scale), px(r * scale)), px(0.0), false, true, at(cx - r, cy));
        path.arc_to(point(px(r * scale), px(r * scale)), px(0.0), false, true, at(cx + r, cy));
        path.close();
    };
    let mut groups: [(PathBuilder, Hsla); 4] = [
        (PathBuilder::fill(), ink),
        (PathBuilder::fill(), crit),
        (PathBuilder::stroke(px(stroke * scale)), faint),
        (PathBuilder::stroke(px(stroke * scale)), rule),
    ];
    for (index, cell) in meter.cells().into_iter().enumerate() {
        let cx = (index % SIDE) as f32 * PITCH + 12.0;
        let cy = (index / SIDE) as f32 * PITCH + 12.0;
        let (slot, r) = match cell {
            Cell::Used => (0, 8.0),
            Cell::Over => (1, 8.0),
            Cell::Free => (2, ring),
            Cell::Quiet => (3, ring),
        };
        circle(&mut groups[slot].0, cx, cy, r);
    }
    for (path, color) in groups {
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    }
    for marker in meter.markers() {
        let (row, color) = match marker {
            Marker::Warn(row) => (row, muted),
            Marker::Critical(row) => (row, alert),
        };
        let y = row as f32 * PITCH + 12.0;
        let mut path = PathBuilder::fill();
        path.add_polygon(&[at(242.0, y), at(252.0, y - 6.0), at(252.0, y + 6.0)], true);
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    }
}

/// "Near limit": an alert-outlined pill, h 24, 12 px.
fn badge(t: &Tokens) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(px(24.0))
        .px(px(10.0))
        .rounded(px(14.0))
        .border_1()
        .border_color(t.alert)
        .text_color(t.alert)
        .text_size(px(12.0))
        .line_height(px(16.0))
        .font_weight(FontWeight::MEDIUM)
        .child("Near limit")
}

/// The big number: serif `size`, then the unit in 13 px muted on the same baseline.
pub fn big(value: &str, unit: &str, size: f32, alert: bool, t: &Tokens) -> Div {
    div()
        .flex()
        .items_end()
        .gap(px(8.0))
        .child(serif(value.to_owned(), size, size).text_color(if alert { t.alert } else { t.ink }).whitespace_nowrap())
        .when(!unit.is_empty(), |row| {
            // DM Sans 13 sits on the serif's baseline about a fifth of the size up.
            row.child(div().pb(px(size * 0.08)).text_size(px(13.0)).text_color(t.muted).child(unit.to_owned()))
        })
}

/// The quiet line under a meter, with a clock when stale; it wraps in a narrow column.
pub fn caption(text: &str, tone: Tone, t: &Tokens) -> Div {
    let words = div().min_w_0().child(text.to_owned());
    let line = div().flex().items_start().gap(px(6.0)).text_size(px(13.0)).line_height(px(20.0));
    match tone {
        Tone::Muted => line.text_color(t.muted).child(words),
        Tone::Stale => line.text_color(t.stale).child(div().pt(px(3.0)).child(Icon::Clock.draw(14.0, t.stale))).child(words),
    }
}

/// How big a stacked meter is drawn.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Size {
    /// The Usage page's columns: a 24 px pitch and a 64 px number.
    Large,
    /// The detail page's pair: a 16 px pitch and a 48 px number.
    Stack,
}

impl Size {
    /// (pitch, number size, gap, space above the number).
    const fn metrics(self) -> (f32, f32, f32, f32) {
        match self {
            Self::Large => (PITCH, 64.0, 16.0, 16.0),
            Self::Stack => (16.0, 48.0, 12.0, 8.0),
        }
    }
}

/// A meter, stacked: label (min h 24), waffle, then the number and caption.
pub fn stacked(meter: &Meter, size: Size, t: &Tokens) -> Div {
    let (pitch, number_size, gap, above) = size.metrics();
    let number = meter.value.as_deref().map(|value| big(value, if value == "—" { "" } else { "used" }, number_size, meter.alert, t));
    div()
        .flex()
        .flex_col()
        .gap(px(gap))
        .min_w_0()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .min_h(px(24.0))
                .text_size(px(14.0))
                .font_weight(FontWeight::SEMIBOLD)
                .child(meter.window.clone())
                .when(meter.badge, |row| row.child(badge(t))),
        )
        .child(waffle(meter.waffle, pitch, t))
        .child(div().flex().flex_col().gap(px(4.0)).mt(px(above)).children(number).child(caption(&meter.caption, meter.tone, t)))
}
