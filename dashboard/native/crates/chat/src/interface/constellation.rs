//! The turn constellation, "This turn" in the rail (design: "3D · T1–T4", `Gpu3DIntense.tsx`
//! `turnsScene`): the calm one. A turn is phases left to right, each a few marks (a circle
//! for looking, a square for writing, a triangle for acting, a red triangle for a failed
//! step, a haloed dot for the step running now), a small cluster of dust round each mark
//! sized by its steps, exactly one dotted line per link between consecutive steps with a soft
//! pulse moving toward now (the link into the running step in red), and a slow sway in
//! depth. In the rail only the newest phase keeps its name.
//!
//! The geometry is built once per [`TurnShape`] from the design's fixed seed; each frame only
//! projects it into reused buffers. Hovering a mark dims the rest (the cards of T3 and T4
//! are left to the screen).

use std::sync::Arc;

use depth::application::{Frame, Measure, Scene};
use depth::domain::camera::Camera;
use depth::domain::draw::{Blend, DrawList, Face, Mark as Shape, Text};
use depth::domain::fog::Fog;
use depth::domain::order::back_to_front;
use depth::domain::points::Lens;
use depth::domain::seed::Seeded;
use depth::domain::vec3::Vec3;
use depth::interface::stage::{self, Stage};
use gpui::{div, prelude::*, AnyElement, App, Entity, SharedString, Window};
use waffle::zoom::Borders;
use waffle::px;
use waffle::text::tracked;
use waffle::{Mode, Waffle};

use super::routing::{palette, ACCENT, FAINT, INK, MUTED};
use super::routing::Look;
use crate::domain::constellation::{end_word, Family, TurnShape};

/// The mocks' phase span, kept exact (see the routing scene).
#[allow(clippy::approx_constant)]
const PHASES: f64 = 6.28;
const SEED: u64 = 11;
const FOG: Fog = Fog { near: 1.6, span: 38.0, floor: 0.25 };
/// How much a hovered mark dims everything that is not next to it.
const DIM: f32 = 0.68;

/// A dust grain round a mark.
#[derive(Clone, Copy)]
struct Grain {
    p: Vec3,
    s: f32,
    ph: f32,
}

struct Star {
    family: Family,
    phase: usize,
    steps: u32,
    at: Vec3,
    dust: Vec<Grain>,
}

/// One dotted line between two consecutive steps.
struct Link {
    from: usize,
    to: usize,
    cross: bool,
    age: f32,
    failed: bool,
    speed: f32,
}

struct Field {
    p: Vec<Vec3>,
    s: Vec<f32>,
    tw: Vec<f32>,
    warm: Vec<bool>,
}

/// A phase's name, anchored over its middle mark.
struct Caption {
    name: Arc<str>,
    count: Arc<str>,
    anchor: Vec3,
    odd: bool,
}

struct Geometry {
    stars: Vec<Star>,
    links: Vec<Link>,
    field: Field,
    captions: Vec<Caption>,
    /// Whether the last mark is the step running now and a mark comes before it: the link
    /// between the two is the inflow, drawn on its own. A turn whose only mark is running
    /// has no inflow.
    running: bool,
}

fn gauss3(rnd: &mut Seeded) -> Vec3 {
    Vec3::new(rnd.normal(), rnd.normal(), rnd.normal())
}

impl Geometry {
    /// Draws everything random once, in the mocks' order.
    fn build(shape: &TurnShape) -> Self {
        let mut rnd = Seeded::new(SEED);
        let last_phase = shape.phases.len().saturating_sub(1).max(1) as f32;
        let mut stars: Vec<Star> = Vec::new();
        let mut captions = Vec::with_capacity(shape.phases.len());
        for (i, phase) in shape.phases.iter().enumerate() {
            let cx = -8.5 + (i as f32 / last_phase) * 16.5;
            let sign = if i % 2 == 1 { -1.0 } else { 1.0 };
            let cy = sign * (1.3 + rnd.unit());
            let cz = rnd.normal() * 1.6;
            let ang = rnd.normal() * 0.25 + if i % 2 == 1 { 0.4 } else { -0.4 };
            let first = stars.len();
            let n = phase.marks.len();
            for (k, mark) in phase.marks.iter().enumerate() {
                let s = k as f32 - (n as f32 - 1.0) / 2.0;
                let at = Vec3::new(
                    cx + s * 0.62 * ang.cos() + rnd.normal() * 0.1,
                    cy + s * 0.62 * ang.sin() + rnd.normal() * 0.22,
                    cz + rnd.normal() * 0.4,
                );
                stars.push(Star { family: mark.family, phase: i, steps: mark.steps, at, dust: Vec::new() });
            }
            // A phase with no marks has nothing to name.
            if let Some(middle) = stars.get(first + n / 2) {
                captions.push(Caption { name: Arc::clone(&phase.name), count: phase.steps().to_string().into(), anchor: middle.at, odd: i % 2 == 1 });
            }
        }
        for star in &mut stars {
            let r = 0.3 + (star.steps as f32).sqrt() * 0.22;
            for _ in 0..12 + star.steps * 9 {
                let d = r * rnd.normal().abs() * 0.9;
                let v = gauss3(&mut rnd).normalized();
                star.dust.push(Grain { p: v * d, s: 0.5 + rnd.unit(), ph: rnd.unit() * PHASES as f32 });
            }
        }
        let running = shape.live && stars.len() >= 2 && stars.last().is_some_and(|s| s.family == Family::Running);
        let mut field = Field { p: Vec::with_capacity(700), s: Vec::with_capacity(700), tw: Vec::with_capacity(700), warm: Vec::with_capacity(700) };
        for _ in 0..700 {
            field.p.push(Vec3::new(rnd.normal() * 11.0, rnd.normal() * 5.0, rnd.normal() * 6.0 - 1.0));
            field.s.push(if rnd.rnd() < 0.05 { 2.0 } else { 0.6 + rnd.unit() * 0.9 });
            field.tw.push(rnd.unit() * PHASES as f32);
            field.warm.push(rnd.rnd() < 0.08);
        }
        // One link between each pair of consecutive steps; the last one is the inflow while a
        // step runs, drawn on its own.
        let upto = if running { stars.len() - 1 } else { stars.len() };
        let mut links = Vec::with_capacity(upto);
        for to in 1..upto {
            let from = to - 1;
            let (a, b) = (&stars[from], &stars[to]);
            links.push(Link {
                from,
                to,
                cross: a.phase != b.phase,
                age: b.phase as f32 / last_phase,
                failed: a.family == Family::Failed || b.family == Family::Failed,
                speed: 0.04 + rnd.unit() * 0.04,
            });
        }
        Self { stars, links, field, captions, running }
    }
}

/// A point `u` of the way along the link from `a` to `b`: straight, or bowed sideways and
/// lifted in depth when it crosses phases.
fn along(a: Vec3, b: Vec3, side: f32, lift: f32, u: f32) -> Vec3 {
    let d = b - a;
    let len = d.x.hypot(d.y).max(1e-6);
    let span = (d.length() / 4.0).min(1.0);
    let bow = (std::f32::consts::PI * u).sin();
    let (bulge, rise) = (bow * side * span, bow * lift * span);
    Vec3::new(a.x + d.x * u - d.y / len * bulge, a.y + d.y * u + d.x / len * bulge, a.z + d.z * u + rise)
}

/// The turn constellation as a [`Scene`].
pub struct TurnScene {
    shape: TurnShape,
    dark: bool,
    geo: Geometry,
    hover: Option<usize>,
    depths: Vec<f32>,
    order: Vec<u32>,
}

impl TurnScene {
    /// A scene for `shape` in a dark or light theme.
    pub fn new(shape: TurnShape, dark: bool) -> Self {
        let geo = Geometry::build(&shape);
        Self { shape, dark, geo, hover: None, depths: Vec::with_capacity(64), order: Vec::with_capacity(64) }
    }

    /// Shows `shape` (rebuilding only when it changed) in a dark or light theme; true when it
    /// changed.
    pub fn set(&mut self, shape: &TurnShape, dark: bool) -> bool {
        let changed = *shape != self.shape || dark != self.dark;
        if changed {
            self.geo = Geometry::build(shape);
            self.shape = shape.clone();
            self.dark = dark;
            self.hover = None;
        }
        changed
    }

    /// Marks mark `index` (in order, oldest first) as hovered, or none.
    pub fn hover(&mut self, index: Option<usize>) {
        self.hover = index.filter(|&i| i < self.geo.stars.len());
    }

    fn camera(w: f32, h: f32, t: f32, small: bool) -> Camera {
        let yaw = (t * 0.12).sin() * 0.14 + 0.12;
        let pitch = 0.16 + (t * 0.17).sin() * 0.05;
        let settle = t.min(9.0);
        let dist = 24.0 - settle * 0.25;
        let look = Vec3::new(0.6 + settle * 0.08, 0.0, 0.0);
        let eye = Vec3::new(look.x + yaw.sin() * dist, look.y + pitch.sin() * dist, look.z + yaw.cos() * dist);
        Camera::look_at(eye, look, h.min(w / 1.6) * if small { 1.75 } else { 1.55 }, (w / 2.0, h / 2.0))
    }

    /// How much mark `i` stays lit while another is hovered.
    fn lit(&self, i: usize) -> f32 {
        match self.hover {
            Some(h) if i != h && i + 1 != h && i != h + 1 => 1.0 - DIM,
            _ => 1.0,
        }
    }
}

impl Scene for TurnScene {
    fn busy(&self) -> bool {
        self.shape.live
    }

    fn draw(&mut self, frame: Frame, measure: &mut dyn Measure, out: &mut DrawList) {
        let (w, h, t) = (frame.width, frame.height, frame.t);
        if w < 1.0 || h < 1.0 || self.geo.stars.is_empty() {
            return;
        }
        let small = h < 400.0;
        let ss = if small { (h / 420.0).max(0.42) } else { 1.0 };
        let camera = Self::camera(w, h, t, small);
        let mut lens = Lens::new(camera, FOG, 23.0 * ss * if small { 1.4 } else { 1.0 });
        lens.clip_x = Some((-8.0, w + 8.0));
        lens.clip_y = Some((-8.0, h + 8.0));
        let a = if self.dark { 1.0 } else { 0.7 };
        out.set_blend(if self.dark { Blend::Add } else { Blend::Over });
        let geo = &self.geo;
        // The field: dust in a long slab.
        for i in 0..geo.field.p.len() {
            let twinkle = 0.75 + 0.25 * (t * 1.3 + geo.field.tw[i]).sin();
            lens.dot(geo.field.p[i], geo.field.s[i], 0.4 * a * twinkle, if geo.field.warm[i] { ACCENT } else { INK }, out);
        }
        // Links, older ones fainter: the turn reads left to right as one flow.
        for link in &geo.links {
            let (pa, pb) = (geo.stars[link.from].at, geo.stars[link.to].at);
            let touch = self.hover.is_some_and(|h| link.from == h || link.to == h);
            let base = (0.35 + 0.35 * link.age) * a * if small { 1.2 } else { 1.0 };
            let line = if touch { 0.95 } else if self.hover.is_some() { base * (1.0 - DIM) } else { base };
            let (side, lift) = if link.cross { (0.6, 0.5) } else { (0.0, 0.0) };
            let dots = match (link.cross, small) {
                (true, true) => 70,
                (true, false) => 140,
                (false, true) => 22,
                (false, false) => 40,
            };
            for k in 0..dots {
                let u = k as f32 / dots as f32;
                let pulse = 0.5 + 0.5 * ((u - t * link.speed * 3.0) * 18.0).sin();
                let flow = 0.55 + 0.45 * pulse * pulse * pulse;
                let ink = if link.failed && u > 0.5 { ACCENT } else { INK };
                lens.dot(along(pa, pb, side, lift, u), if touch { 1.25 } else { 0.9 }, line * flow, ink, out);
            }
        }
        // The link into the running step, in the accent.
        if let (true, [.., src, dst]) = (geo.running, geo.stars.as_slice()) {
            let (src, dst) = (src.at, dst.at);
            let last = geo.stars.len() - 1;
            let dim = self.lit(last).min(self.lit(last - 1));
            for k in 0..90 {
                let u = k as f32 / 90.0;
                let pulse = 0.5 + 0.5 * ((u - t * 0.6) * 16.0).sin();
                let flow = 0.5 + 0.5 * pulse * pulse * pulse;
                lens.dot(along(src, dst, 0.0, 0.0, u), 1.0, (0.45 + 0.35 * u) * flow * a * dim, ACCENT, out);
            }
        }
        // Clusters, far to near.
        self.depths.clear();
        self.depths.extend(geo.stars.iter().map(|s| (s.at - camera.eye).dot(camera.forward)));
        back_to_front(&self.depths, &mut self.order);
        for &si in &self.order {
            let s = &geo.stars[si as usize];
            let hot = s.family == Family::Running;
            let breathe = if hot { 1.0 + 0.18 * (t * 4.0).sin() } else { 1.0 };
            let ink = if hot || s.family == Family::Failed { ACCENT } else { INK };
            let lit = self.lit(si as usize);
            for g in &s.dust {
                let angle = (t * 0.25 + g.ph) * 0.3;
                let (sn, cs) = angle.sin_cos();
                let v = Vec3::new(g.p.x * cs - g.p.z * sn, g.p.y, g.p.x * sn + g.p.z * cs) * breathe;
                lens.dot(s.at + v, g.s, 0.4 * lit * a * (0.6 + 0.4 * (t * 2.0 + g.ph).sin()), ink, out);
            }
        }
        // The marks themselves, on top, never additive.
        out.set_blend(Blend::Over);
        for &si in &self.order {
            let s = &geo.stars[si as usize];
            let Some(q) = camera.project(s.at) else { continue };
            let k = 23.0 / q.z * ss;
            let r = if s.family == Family::Running { 4.0 * k } else { (2.6 + (s.steps as f32).sqrt() * 1.6) * k };
            let r = r.max(if small { 1.6 } else { 0.0 });
            let alpha = FOG.fade(q.z) * 0.95 * self.lit(si as usize);
            match s.family {
                Family::Running => {
                    let halo = 10.0 * k * (1.0 + 0.15 * (t * 4.0).sin());
                    out.dot(q.x, q.y, halo * 2.0, 0.9, ACCENT, Shape::Ring, if small { 1.0 } else { 1.4 });
                    out.dot(q.x, q.y, 8.0 * k, 1.0, ACCENT, Shape::Disc, 0.0);
                }
                Family::Write => out.dot(q.x, q.y, r * 1.7, alpha, INK, Shape::Square, 0.0),
                Family::Act => out.dot(q.x, q.y, r * 0.92, alpha, INK, Shape::Triangle, 0.0),
                Family::Failed => out.dot(q.x, q.y, r * 0.92, alpha, ACCENT, Shape::Triangle, 0.0),
                Family::Look => out.dot(q.x, q.y, r * 2.0, alpha, INK, Shape::Disc, 0.0),
            }
            if self.hover == Some(si as usize) {
                out.dot(q.x, q.y, (r + if small { 4.0 } else { 7.0 }) * 2.0, 0.85, INK, Shape::Ring, 1.0);
            }
            if s.steps > 1 && !small {
                let count: Arc<str> = s.steps.to_string().into();
                out.text(Text { x: q.x + r + 4.0, y: q.y - r * 0.4, text: count, face: Face::Mono, size: 11.0, ink: MUTED, alpha: 0.8 * FOG.fade(q.z) });
            }
        }
        // Phase names, italic serif, then the count in mono; the rail keeps the newest only.
        let (name_size, edge, end_size) = if small { (13.0, 8.0, 11.0) } else { (17.0, 18.0, 13.0) };
        let live = self.shape.live;
        let count = geo.captions.len();
        for (i, c) in geo.captions.iter().enumerate() {
            let last = i + 1 == count;
            if small && !last {
                continue;
            }
            let Some(q) = camera.project(c.anchor + Vec3::new(0.0, if c.odd { -1.7 } else { 1.9 }, 0.0)) else { continue };
            let w_name = measure.width(&c.name, Face::SerifItalic, name_size);
            let w_count = measure.width(&c.count, Face::Mono, 11.0);
            // Centred over its mark, but kept inside the picture on both sides.
            let x0 = (w - w_name - w_count - 12.0).min(q.x - (w_name + w_count + 6.0) / 2.0).max(edge);
            let ink = if last && live { ACCENT } else { MUTED };
            out.text(Text { x: x0, y: q.y, text: Arc::clone(&c.name), face: Face::SerifItalic, size: name_size, ink, alpha: 0.9 });
            out.text(Text { x: x0 + w_name + 6.0, y: q.y, text: Arc::clone(&c.count), face: Face::Mono, size: 11.0, ink: FAINT, alpha: 0.9 });
        }
        out.text(Text { x: edge + 2.0, y: h - edge, text: "start".into(), face: Face::SerifItalic, size: end_size, ink: FAINT, alpha: 0.9 });
        let end = end_word(live);
        let w_end = measure.width(end, Face::SerifItalic, end_size);
        out.text(Text { x: w - edge - w_end - 2.0, y: h - edge, text: end.into(), face: Face::SerifItalic, size: end_size, ink: if live { ACCENT } else { FAINT }, alpha: 0.9 });
    }
}

/// The stage behind a "This turn" block, kept across frames.
pub type TurnStage = Stage<TurnScene>;

/// The moment a still frame shows (the design's settled frame).
pub const STILL_AT: f32 = super::routing::STILL_AT;

/// A stage for `shape` in theme `t`.
pub fn stage(shape: &TurnShape, t: &Waffle) -> TurnStage {
    Stage::new(TurnScene::new(shape.clone(), t.mode == Mode::Dark), palette(t), t.desk, STILL_AT).at_most(super::routing::FPS)
}

/// The scene alone, filling its parent.
pub fn scene(stage: &Entity<TurnStage>, shape: &TurnShape, t: &Waffle, look: Look, cx: &mut App) -> AnyElement {
    let dark = t.mode == Mode::Dark;
    let still = look == Look::Still;
    let (pal, ground) = (palette(t), t.desk);
    stage.update(cx, |s, _| {
        if s.scene_mut().set(shape, dark) {
            s.wake();
        }
        s.set_palette(pal, ground);
        s.set_still(still);
    });
    div().size_full().child(stage::view(stage, cx)).into_any_element()
}

/// The rail's "This turn" block: its label, the scene (`height` tall, on the desk tone, in a
/// rule), then Time, Steps and Plan. The scene's state lives in the window under `id`.
pub fn this_turn(id: &'static str, shape: &TurnShape, height: f32, look: Look, t: &Waffle, window: &mut Window, cx: &mut App) -> AnyElement {
    if look == Look::Off {
        // No scene: the label and the lines say it in words.
        return div().flex().flex_col().gap(px(6.0)).text_size(px(13.0)).child(tracked("This turn", 12.0, 0.6, t.muted).line_height(px(16.0))).children(lines(shape, t)).into_any_element();
    }
    let holder = window.use_keyed_state(id, cx, |_, _| None::<Entity<TurnStage>>);
    let existing = holder.read(cx).clone();
    let stage = match existing {
        Some(stage) => stage,
        None => {
            let created = cx.new(|_| stage(shape, t));
            holder.update(cx, |h, _| *h = Some(created.clone()));
            created
        }
    };
    let inner = scene(&stage, shape, t, look, cx);
    div().flex().flex_col().gap(px(6.0)).text_size(px(13.0))
        .child(tracked("This turn", 12.0, 0.6, t.muted).line_height(px(16.0)))
        .child(div().h(px(height)).overflow_hidden().bg(t.desk).border_w(1.0).border_color(t.rule).rounded(px(10.0)).child(inner))
        .children(lines(shape, t))
        .into_any_element()
}

/// The rows under the scene: Time, Steps and Plan.
fn lines(shape: &TurnShape, t: &Waffle) -> [gpui::Div; 3] {
    shape.lines().map(|(label, value)| {
        div().flex().gap(px(12.0))
            .child(div().w(px(44.0)).flex_none().text_color(t.faint).child(label))
            .child(div().child(SharedString::from(value.to_string())))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::constellation::{Mark, Phase};
    use crate::infrastructure::fixture::design_turn;

    #[test]
    fn the_design_turn_has_one_star_per_mark_and_one_link_between_each_pair() {
        let shape = design_turn(true);
        let geo = Geometry::build(&shape);
        assert_eq!(geo.stars.len(), shape.marks().count());
        assert!(geo.running);
        // The last link is the inflow, drawn on its own.
        assert_eq!(geo.links.len(), geo.stars.len() - 2);
        assert_eq!(geo.captions.len(), 7);
        let done = Geometry::build(&design_turn(false));
        assert!(!done.running);
        assert_eq!(done.links.len(), done.stars.len() - 1);
    }

    #[test]
    fn the_same_shape_draws_the_same_geometry_and_a_frame_fills_dots() {
        let shape = design_turn(false);
        let (a, b) = (Geometry::build(&shape), Geometry::build(&shape));
        assert_eq!(a.stars.iter().map(|s| s.at).collect::<Vec<_>>(), b.stars.iter().map(|s| s.at).collect::<Vec<_>>());
        struct Flat;
        impl Measure for Flat {
            fn width(&mut self, text: &str, _: Face, size: f32) -> f32 {
                text.chars().count() as f32 * size * 0.5
            }
        }
        let mut scene = TurnScene::new(shape, true);
        let mut out = DrawList::default();
        scene.draw(Frame { width: 286.0, height: 170.0, t: 6.0, dt: 0.0, still: true }, &mut Flat, &mut out);
        assert!(out.len() > 500, "{} dots", out.len());
        assert!(out.texts.iter().any(|t| &*t.text == "end"));
    }

    fn drawn(shape: TurnShape) -> DrawList {
        struct Flat;
        impl Measure for Flat {
            fn width(&mut self, text: &str, _: Face, size: f32) -> f32 {
                text.chars().count() as f32 * size * 0.5
            }
        }
        let mut out = DrawList::default();
        TurnScene::new(shape, true).draw(Frame { width: 286.0, height: 170.0, t: 6.0, dt: 0.0, still: true }, &mut Flat, &mut out);
        out
    }

    fn turn(phases: Vec<Phase>, live: bool) -> TurnShape {
        TurnShape { phases, live, time: "9s".into(), steps: "ran 1".into(), plan: "+1%".into() }
    }

    #[test]
    fn a_turn_whose_only_step_is_running_draws_without_an_inflow() {
        // A turn that starts by running a command: one running mark, nothing to flow in from.
        // 1.0.1 indexed the mark before it and crashed.
        let shape = turn(vec![Phase { name: "Running ls".into(), marks: vec![Mark { family: Family::Running, steps: 1 }] }], true);
        assert!(drawn(shape.clone()).texts.iter().any(|t| &*t.text == "now"));
        let geo = Geometry::build(&shape);
        assert!(!geo.running);
        assert!(geo.links.is_empty());
    }

    #[test]
    fn a_caption_stays_inside_the_picture() {
        // One mark sits in the middle-left; its caption was centred on it and ran off the left edge.
        let shape = turn(vec![Phase { name: "Reading 1 file".into(), marks: vec![Mark { family: Family::Look, steps: 2 }] }], false);
        let out = drawn(shape);
        let caption = out.texts.iter().find(|t| &*t.text == "Reading 1 file").expect("the caption is drawn");
        assert!(caption.x >= 0.0, "the caption starts at {}", caption.x);
    }

    #[test]
    fn a_phase_with_no_marks_gets_no_caption() {
        let shape = turn(
            vec![
                Phase { name: "Reading".into(), marks: Vec::new() },
                Phase { name: "Editing a".into(), marks: vec![Mark { family: Family::Write, steps: 1 }] },
            ],
            false,
        );
        let geo = Geometry::build(&shape);
        assert_eq!(geo.stars.len(), 1);
        assert_eq!(geo.captions.iter().map(|c| &*c.name).collect::<Vec<_>>(), ["Editing a"]);
        assert!(drawn(shape).texts.iter().any(|t| &*t.text == "Editing a"));
    }
}
