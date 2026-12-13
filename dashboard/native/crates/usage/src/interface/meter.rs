//! A window meter: the window's name (with "Near limit" when raised), the waffle, then the big
//! number and its quiet line. The waffle is one canvas: 100 dots at a 24 px pitch (r 8, rings
//! of 1.5 px) and the level triangles at the right.
//!
//! Interaction (the "Dashboard · Hover meter" and "Keyboard focus" frames): the dot under the
//! pointer swells to 1.3× inside a 24 px ink ring, with "Dot 84 of 100" on an ink label above
//! its row; while one meter of a card is pointed at, the others in the card ([`CARD`]) fade to
//! half; and Tab reaches each waffle, ringed as every Waffle piece is.

use std::hash::{Hash, Hasher};
use std::sync::OnceLock;
use std::time::Instant;

use gpui::{
    canvas, div, font, point, prelude::*, relative, size, Bounds, DispatchPhase, Div, ElementId, FontWeight, Hitbox, HitboxBehavior, Hsla, MouseMoveEvent,
    PathBuilder, Pixels, Point, SharedString, TextAlign, TextRun,
};
use waffle::zoom::Borders;
use waffle::px;
use waffle::focus::{focusable, Ring};
use waffle::icon::Icon;
use waffle::text::serif;
use waffle::theme::face;
use waffle::{Mode, Waffle as Tokens};

use crate::domain::copy::Detail;
use crate::domain::model::{Meter, Tone};
use crate::domain::sizes::{Arrangement, DetailSizes, Sizes};
use crate::domain::waffle::{loading_band, loading_opacity, Cell, Marker, Waffle, SIDE};

/// The design's pitch for a large meter.
pub const PITCH: f32 = 24.0;

/// The hover group a card of meters names (`.group(CARD)`): while one of its meters is
/// pointed at, the others fade.
pub const CARD: &str = "waffle-meters";

/// How far a meter fades while another in its card is pointed at.
const RECEDED: f32 = 0.5;
/// The hovered dot's swell.
const SWELL: f32 = 1.3;
/// The dot label: 100 × 28, r 6, 12/16, its bottom 6 px above the dot's row.
const LABEL: (f32, f32, f32) = (100.0, 28.0, 6.0);
const LABEL_RISE: f32 = 34.0;

/// The dot (0 to 99) under `at`, a point inside a waffle drawn at `scale`; `None` outside the
/// grid or past its edge.
pub fn dot_at(at: Point<Pixels>, scale: f32) -> Option<usize> {
    // The pointer is in device pixels; the pitch is a design size.
    let pitch = PITCH * scale * waffle::zoom();
    let (x, y) = (f32::from(at.x) / pitch, f32::from(at.y) / pitch);
    let side = SIDE as f32;
    if !(0.0..side).contains(&x) || !(0.0..side).contains(&y) {
        return None;
    }
    // Truncation is the floor here: both are within 0..10.
    Some(y as usize * SIDE + x as usize)
}

/// What the label over a hovered dot says: "Dot 84 of 100".
pub fn dot_label(dot: usize) -> String {
    format!("Dot {} of {}", dot + 1, SIDE * SIDE)
}

/// The label's top-left corner in the waffle's own 256 × 240 space: centred over the dot,
/// kept from running more than 8 px past either side.
fn label_origin(dot: usize) -> (f32, f32) {
    let cx = (dot % SIDE) as f32 * PITCH + PITCH / 2.0;
    let top = (dot / SIDE) as f32 * PITCH;
    ((cx - LABEL.0 / 2.0).clamp(-8.0, 164.0), top - LABEL_RISE)
}

/// The waffle at `pitch` px per dot, with its level marks at the right when `marks`.
pub fn waffle(meter: Waffle, pitch: f32, marks: bool, t: &Tokens) -> impl IntoElement {
    let scale = pitch / PITCH;
    let colors = (t.ink, t.crit, t.faint, t.rule, t.muted, t.alert);
    canvas(|_, _, _| (), move |bounds, (), window, _| paint(meter, scale, marks, colors, bounds, None, window))
        .w(px(256.0 * scale))
        .h(px(240.0 * scale))
        .flex_none()
}

/// The waffle that answers the pointer and the keyboard: the dot under the pointer swells in
/// its ring with its label above, and the waffle is a tab stop (`id` names it).
pub fn live_waffle(id: impl Into<ElementId>, meter: Waffle, pitch: f32, marks: bool, t: &Tokens) -> impl IntoElement {
    let scale = pitch / PITCH;
    let colors = (t.ink, t.crit, t.faint, t.rule, t.muted, t.alert);
    let (ink, paper) = (t.ink, t.paper);
    let grid = canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hitbox: Hitbox, window, cx| {
            let hovered = pointed(&hitbox, bounds, scale, window);
            paint(meter, scale, marks, colors, bounds, hovered, window);
            if let Some(dot) = hovered {
                paint_label(dot, scale, bounds, (ink, paper), window, cx);
            }
            // Paint again when the pointer moves to another dot or leaves.
            window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, _| {
                if phase == DispatchPhase::Bubble && pointed(&hitbox, bounds, scale, window) != hovered {
                    window.refresh();
                }
            });
        },
    )
    .size_full();
    // The ring hugs the grid and its marks (256 × 240), not the column it stands in.
    focusable(div().id(id.into()).flex_none().w(px(256.0 * scale)).h(px(240.0 * scale)).rounded(px(2.0)), Ring::on_paper(t)).child(grid)
}

/// The dot under the pointer, when the pointer is over this waffle (and the last input was
/// the pointer, not the keyboard).
fn pointed(hitbox: &Hitbox, bounds: Bounds<Pixels>, scale: f32, window: &gpui::Window) -> Option<usize> {
    hitbox.is_hovered(window).then(|| dot_at(window.mouse_position() - bounds.origin, scale)).flatten()
}

/// The ink label over a hovered dot, "Dot 84 of 100" in paper.
fn paint_label(dot: usize, scale: f32, bounds: Bounds<Pixels>, (ink, paper): (Hsla, Hsla), window: &mut gpui::Window, cx: &mut gpui::App) {
    let (x, y) = label_origin(dot);
    let origin = bounds.origin + point(px(x * scale), px(y * scale));
    let (w, h, r) = LABEL;
    window.paint_quad(gpui::fill(Bounds::new(origin, size(px(w * scale), px(h * scale))), ink).corner_radii(px(r * scale)));
    let text = SharedString::from(dot_label(dot));
    let run = TextRun { len: text.len(), font: font(face::SANS), color: paper, background_color: None, underline: None, strikethrough: None };
    let line_height = px(16.0 * scale);
    let line = window.text_system().shape_line(text, px(12.0 * scale), &[run], None);
    let top = origin + point(px(0.0), (px(h * scale) - line_height) / 2.0);
    // Painting fails only when the glyph atlas is full; the next frame retries.
    line.paint(top, line_height, TextAlign::Center, Some(px(w * scale)), window, cx).ok();
}

/// A ring's stroke and radius at `scale`: hairlines stay at least 1 device px when the grid is
/// drawn small, and the design shrinks the ring as the stroke thickens, so a tiny grid keeps
/// its holes closed.
fn ring_metrics(scale: f32) -> (f32, f32) {
    let stroke = (1.5_f32).max(1.0 / scale);
    (stroke, 8.0 - (stroke - 1.5).max(0.0) / 2.0 - stroke / 2.0)
}

/// A circle of radius `r` centred on (`cx`, `cy`) in the waffle's own space, onto `path`.
fn circle_at(path: &mut PathBuilder, at: &impl Fn(f32, f32) -> Point<Pixels>, scale: f32, cx: f32, cy: f32, r: f32) {
    path.move_to(at(cx + r, cy));
    path.arc_to(point(px(r * scale), px(r * scale)), px(0.0), false, true, at(cx - r, cy));
    path.arc_to(point(px(r * scale), px(r * scale)), px(0.0), false, true, at(cx + r, cy));
    path.close();
}

/// When the loading waffles started dipping: one clock for all, so each draw picks up where
/// the last left off.
fn loading_epoch() -> Instant {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    *EPOCH.get_or_init(Instant::now)
}

/// The waffle while the first number is asked for (LoadingWaffle): rule rings in ten diagonal
/// bands, each dipping to 30 % in turn. Under reduced motion it holds still.
pub fn loading_waffle(pitch: f32, t: &Tokens) -> impl IntoElement {
    let scale = pitch / PITCH;
    let rule = t.rule;
    canvas(|_, _, _| (), move |bounds, (), window, cx| {
        let elapsed = (!cx.reduce_motion()).then(|| loading_epoch().elapsed());
        let at = |x: f32, y: f32| point(bounds.origin.x + px(x * scale), bounds.origin.y + px(y * scale));
        let (stroke, ring) = ring_metrics(scale);
        let mut bands: Vec<PathBuilder> = (0..SIDE).map(|_| PathBuilder::stroke(px(stroke * scale))).collect();
        for index in 0..SIDE * SIDE {
            let (cx, cy) = ((index % SIDE) as f32 * PITCH + 12.0, (index / SIDE) as f32 * PITCH + 12.0);
            circle_at(&mut bands[loading_band(index)], &at, scale, cx, cy, ring);
        }
        for (band, path) in bands.into_iter().enumerate() {
            let opacity = elapsed.map_or(1.0, |elapsed| loading_opacity(band, elapsed));
            if let Ok(path) = path.build() {
                window.paint_path(path, rule.opacity(opacity));
            }
        }
        if elapsed.is_some() {
            window.request_animation_frame();
        }
    })
    .w(px(256.0 * scale))
    .h(px(240.0 * scale))
    .flex_none()
}

fn paint(
    meter: Waffle,
    scale: f32,
    marks: bool,
    colors: (Hsla, Hsla, Hsla, Hsla, Hsla, Hsla),
    bounds: Bounds<Pixels>,
    hovered: Option<usize>,
    window: &mut gpui::Window,
) {
    let (ink, crit, faint, rule, muted, alert) = colors;
    let at = |x: f32, y: f32| point(bounds.origin.x + px(x * scale), bounds.origin.y + px(y * scale));
    let (stroke, ring) = ring_metrics(scale);
    let circle = |path: &mut PathBuilder, cx: f32, cy: f32, r: f32| circle_at(path, &at, scale, cx, cy, r);
    let mut groups: [(PathBuilder, Hsla); 4] = [
        (PathBuilder::fill(), ink),
        (PathBuilder::fill(), crit),
        (PathBuilder::stroke(px(stroke * scale)), faint),
        (PathBuilder::stroke(px(stroke * scale)), rule),
    ];
    let mut swollen = None;
    for (index, cell) in meter.cells().into_iter().enumerate() {
        let cx = (index % SIDE) as f32 * PITCH + 12.0;
        let cy = (index / SIDE) as f32 * PITCH + 12.0;
        let (slot, r) = match cell {
            Cell::Used => (0, 8.0),
            Cell::Over => (1, 8.0),
            Cell::Free => (2, ring),
            Cell::Quiet => (3, ring),
        };
        if hovered == Some(index) {
            swollen = Some((slot, cx, cy, r));
            continue;
        }
        circle(&mut groups[slot].0, cx, cy, r);
    }
    let colors_of = groups.each_ref().map(|(_, color)| *color);
    for (path, color) in groups {
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    }
    // The hovered dot, swollen (its ring's stroke too), inside the 24 px ink ring.
    if let Some((slot, cx, cy, r)) = swollen {
        let mut dot = if slot < 2 { PathBuilder::fill() } else { PathBuilder::stroke(px(stroke * SWELL * scale)) };
        circle(&mut dot, cx, cy, r * SWELL);
        let mut halo = PathBuilder::stroke(px(1.5 * scale));
        circle(&mut halo, cx, cy, 12.0 - 0.75);
        for (path, color) in [(dot, colors_of[slot]), (halo, ink)] {
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        }
    }
    for marker in meter.markers().into_iter().filter(|_| marks) {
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
        .border_w(1.0)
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
            // DM Sans 13 sits on the serif's baseline: its box is lifted by the serif's descent
            // (0.133 of the size) less the unit's own (3.4 px).
            row.child(div().pb(px((size * 0.133 - 3.4).max(0.0))).text_size(px(13.0)).text_color(t.muted).child(unit.to_owned()))
        })
}

/// The quiet line under a meter, with a clock when stale; it wraps in a narrow column.
pub fn caption(text: &str, tone: Tone, t: &Tokens) -> Div {
    // Chrome fits a line the width of its box to within a pixel; gpui's measure is a hair wider, so the box gets 2 px of slack.
    let words = div().min_w_0().mr(px(-2.0)).child(text.to_owned());
    let line = div().flex().items_start().gap(px(6.0)).text_size(px(13.0)).line_height(px(20.0));
    match tone {
        Tone::Muted => line.text_color(t.muted).child(words),
        Tone::Stale => line.text_color(t.stale).child(div().pt(px(3.0)).child(Icon::Clock.draw(14.0, t.stale))).child(words),
    }
}

/// How a meter is drawn: its arrangement, the waffle's pitch, the number's size, and whether
/// the waffle keeps its level marks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeterLook {
    /// The arrangement.
    pub arrangement: Arrangement,
    /// The waffle's pitch.
    pub pitch: f32,
    /// The big number's size.
    pub number: f32,
    /// The level marks.
    pub marks: bool,
}

impl MeterLook {
    /// A provider page's meters at `sizes`.
    pub fn detail(sizes: &DetailSizes) -> Self {
        let (arrangement, pitch, number) = sizes.meters;
        Self { arrangement, pitch, number, marks: true }
    }

    /// The overview's meters at `sizes`.
    pub fn of(sizes: &Sizes) -> Self {
        Self { arrangement: sizes.arrangement, pitch: sizes.pitch, number: sizes.number, marks: sizes.marks() }
    }
}

/// The window's name, with "Near limit" beside it when raised: 14/600 (13/500 muted, a small
/// warn mark instead of the badge, in a compact card).
fn label(meter: &Meter, small: bool, t: &Tokens) -> Div {
    let row = div().flex().items_center().gap(px(8.0)).min_w_0();
    if small {
        // A narrow column puts "Near limit" under the window's name.
        return row
            .flex_wrap()
            .gap_y(px(2.0))
            .text_size(px(13.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(t.muted)
            .child(meter.window.clone())
            .when(meter.badge, |row| {
                row.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .text_size(px(12.0))
                        .text_color(t.alert)
                        .child(Icon::Warn.draw(12.0, t.alert))
                        .child("Near limit"),
                )
            });
    }
    row.justify_between()
        .min_h(px(24.0))
        .text_size(px(14.0))
        .font_weight(FontWeight::SEMIBOLD)
        .child(meter.window.clone())
        .when(meter.badge, |row| row.child(badge(t)))
}

/// A meter, drawn as `look` says. It fades while another meter of its card ([`CARD`]) is
/// pointed at.
pub fn meter(meter: &Meter, look: MeterLook, t: &Tokens) -> Div {
    let number = meter.value.as_deref().map(|value| big(value, if value == "—" { "" } else { "used" }, look.number, meter.alert, t));
    let dots = live_waffle(waffle_id(meter), meter.waffle, look.pitch, look.marks, t);
    let caption = caption(if look.arrangement == Arrangement::Small { &meter.compact_caption } else { &meter.caption }, meter.tone, t);
    // Only the stacked meters (wide and up) have room under them for the card; beside and
    // compact rows, the next meter would paint over it.
    let card = meter.detail.as_ref().filter(|_| matches!(look.arrangement, Arrangement::Stacked { .. })).map(|detail| detail_card(detail, look.pitch / PITCH, t));
    arranged(meter, look, number, dots, caption, t)
        .relative()
        .group(DETAIL_GROUP)
        .children(card)
        .group_hover(CARD, |style| style.opacity(RECEDED))
        .hover(|style| style.opacity(1.0))
}

/// The hover group of one meter: its detail card shows while the pointer is anywhere on it.
const DETAIL_GROUP: &str = "meter-detail";
/// The card opens this far under the meter, over the empty space below, so nothing moves.
const DETAIL_GAP: f32 = 17.0;
/// The card's labels and alert value: the dark theme's, which are made to read on ink.
fn on_ink() -> Tokens {
    Tokens::new(Mode::Dark)
}

/// The detail card ("Used", "Exact reset", "Status", "Seen at"): the ink tooltip, the only
/// floating surface, 12/20 at the waffle's width. It is invisible until its meter is pointed at
/// (a deferred element could not see the meter's hover group).
fn detail_card(detail: &Detail, scale: f32, t: &Tokens) -> impl IntoElement {
    let dark = on_ink();
    let row = |label: &'static str, value: String, color: Hsla| {
        div()
            .flex()
            .justify_between()
            .gap(px(12.0))
            .child(div().text_color(dark.muted).child(label))
            .child(div().text_color(color).child(value))
    };
    let used = if detail.status == "OK" { t.paper } else { dark.alert };
    div()
        .absolute()
        .top(relative(1.0))
        .left_0()
        .mt(px(DETAIL_GAP))
        .w(px(256.0 * scale))
        .invisible()
        .group_hover(DETAIL_GROUP, |style| style.visible())
        .py(px(8.0))
        .px(px(12.0))
        .flex()
        .flex_col()
        .rounded(px(6.0))
        .bg(t.ink)
        .text_color(t.paper)
        .text_size(px(12.0))
        .line_height(px(20.0))
        .child(row("Used", detail.used.clone(), used))
        .child(row("Exact reset", detail.reset.clone(), t.paper))
        .child(row("Status", detail.status.to_owned(), t.paper))
        .child(row("Seen at", detail.seen_at.clone(), t.paper))
}

/// The waffle's id: two providers both have a "5-hour" meter, so the id hashes what the
/// meter says, which differs between them.
fn waffle_id(meter: &Meter) -> ElementId {
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    meter.window.hash(&mut hash);
    meter.caption.hash(&mut hash);
    meter.value.hash(&mut hash);
    ElementId::NamedInteger("waffle".into(), hash.finish())
}

fn arranged(meter: &Meter, look: MeterLook, number: Option<Div>, dots: impl IntoElement, caption: Div, t: &Tokens) -> Div {
    match look.arrangement {
        Arrangement::Stacked { roomy } => {
            let (gap, above) = if roomy { (16.0, 16.0) } else { (12.0, 8.0) };
            div()
                .flex()
                .flex_col()
                .gap(px(gap))
                .min_w_0()
                .child(label(meter, false, t))
                .child(dots)
                .child(div().flex().flex_col().gap(px(4.0)).mt(px(above)).children(number).child(caption))
        }
        Arrangement::Side => div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .min_w_0()
            .child(label(meter, false, t))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(24.0))
                    .child(dots)
                    .child(div().flex().flex_col().gap(px(8.0)).min_w_0().children(number).child(caption)),
            ),
        Arrangement::Small => div()
            .flex()
            .items_center()
            .gap(px(16.0))
            .py(px(12.0))
            .min_w_0()
            .child(div().p(px(4.0)).child(dots))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .min_w_0()
                    .child(label(meter, true, t))
                    .child(number.unwrap_or_else(|| serif("…", 40.0, 40.0).text_color(t.faint)))
                    .child(caption),
            ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, y: f32) -> Point<Pixels> {
        point(px(x), px(y))
    }

    #[test]
    fn the_dot_under_the_pointer_counts_row_by_row() {
        assert_eq!(dot_at(at(0.0, 0.0), 1.0), Some(0));
        assert_eq!(dot_at(at(239.0, 0.0), 1.0), Some(9));
        assert_eq!(dot_at(at(84.0, 204.0), 1.0), Some(83));
        assert_eq!(dot_at(at(239.9, 239.9), 1.0), Some(99));
    }

    #[test]
    fn no_dot_outside_the_grid_or_on_the_marks() {
        assert_eq!(dot_at(at(-1.0, 10.0), 1.0), None);
        assert_eq!(dot_at(at(245.0, 10.0), 1.0), None);
        assert_eq!(dot_at(at(10.0, 240.0), 1.0), None);
    }

    #[test]
    fn a_small_waffle_scales_the_pitch() {
        assert_eq!(dot_at(at(13.0, 13.0), 0.5), Some(11));
    }

    #[test]
    fn the_label_counts_from_one() {
        assert_eq!(dot_label(83), "Dot 84 of 100");
        assert_eq!(dot_label(0), "Dot 1 of 100");
    }

    #[test]
    fn the_label_centres_over_its_dot_and_stays_near_the_grid() {
        // Dot 84: column 3, row 8 (the Hover meter frame).
        assert_eq!(label_origin(83), (34.0, 158.0));
        assert_eq!(label_origin(0), (-8.0, -34.0));
        assert_eq!(label_origin(9), (164.0, -34.0));
    }
}
