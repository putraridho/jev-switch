//! The 3D routing scene (design: "3D · Brief", "R1–R3 Routing", "Motion", locked 8 Dec
//! 2026; `Gpu3DIntense.tsx`): each provider a 100-dot globe (filled dots are plan used,
//! accent past 80) in a swarm of dust, each recent turn a sheaf of dotted strands from you,
//! the live turn a dense accent stream that launches from you and pours into the provider
//! answering while the rest dims. With workers, the planner view: the planning provider's
//! globe in the middle and each worker a cluster on an orbit around it.
//!
//! It always turns gently: about one turn in two minutes at rest, 1.5 times faster while a
//! turn is live, easing between the two over two seconds ([`depth::domain::spin`]). With
//! reduced motion it shows one settled frame. Drag turns it by hand.
//!
//! [`routing`] is the rail's whole "Routing" block (label row, the scene, one line of
//! counts), from a [`RoutingModel`]. The scene's geometry is built once per model from the
//! design's fixed seed, so the same state draws the same picture as the mocks.

use std::f32::consts::PI;
use std::sync::Arc;

use depth::application::parallel;
use depth::application::{Frame, Measure, Scene};
use depth::domain::camera::Camera;
use depth::domain::draw::{Blend, DrawList, Face, Mark, Text};
use depth::domain::fog::Fog;
use depth::domain::order::back_to_front;
use depth::domain::points::{Lens, Points};
use depth::domain::seed::Seeded;
use depth::domain::shapes::golden_sphere;
use depth::domain::spin::{Spin, REST};
use depth::domain::vec3::Vec3;
use depth::interface::stage::{self, Stage};
use gpui::{
    div, prelude::*, AnyElement, App, Entity, FontWeight, Hsla, MouseButton, MouseDownEvent, MouseMoveEvent, SharedString,
    Window,
};
use waffle::zoom::Borders;
use waffle::px;
use waffle::text::tracked;
use waffle::{Mode, Waffle};

use crate::domain::room::ProviderRoom;

// ---------------------------------------------------------------------------------------
// View model
// ---------------------------------------------------------------------------------------

/// A provider as the scene shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Globe {
    /// Its name ("Claude").
    pub name: Arc<str>,
    /// Plan used, in percent; `None` when it can't be used (not set up, signed out, no balance).
    pub used: Option<u8>,
}

/// What a worker is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkerState {
    /// Working.
    Running,
    /// Finished.
    Done,
    /// Failed.
    Failed,
}

/// A worker in the planner view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Worker {
    /// What it is doing.
    pub state: WorkerState,
    /// Its brief, in a few words.
    pub brief: Arc<str>,
}

/// Everything the routing block shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RoutingModel {
    /// The providers, in the rail's order.
    pub providers: Vec<Globe>,
    /// Where each recent turn went (indexes into `providers`), oldest first.
    pub recent: Vec<usize>,
    /// The provider answering the live turn, if one is running.
    pub live: Option<usize>,
    /// The workers of a planned turn (with `live` set, the scene is the planner view).
    pub workers: Vec<Worker>,
}

/// How the scene is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    /// Moving (unless the app reduces motion).
    #[default]
    Moving,
    /// One settled frame.
    Still,
    /// No scene: the label and the line of counts say it in words.
    Off,
}

impl RoutingModel {
    /// A model from the design's sample notation: `"claude:86,codex:61,grok:-"` (plan used,
    /// `-` = not set up), the recent turns by provider key (a missing or unready one counts
    /// for the first ready provider, as the mocks do), and the live provider's key.
    pub fn from_spec(providers: &str, recent: &[&str], live: Option<&str>) -> Self {
        let parsed: Vec<(&str, Option<u8>)> = providers
            .split(',')
            .filter(|p| !p.is_empty())
            .map(|p| {
                let (key, used) = p.split_once(':').unwrap_or((p, "-"));
                (key, used.parse::<u8>().ok())
            })
            .collect();
        let index = |key: &str| parsed.iter().position(|(k, _)| *k == key);
        let first_ready = parsed.iter().position(|(_, used)| used.is_some());
        let recent = recent
            .iter()
            .filter_map(|key| index(key).filter(|&i| parsed[i].1.is_some()).or(first_ready))
            .collect();
        Self {
            providers: parsed.iter().map(|(key, used)| Globe { name: words::name_of(key).into(), used: *used }).collect(),
            recent,
            live: live.and_then(index),
            workers: Vec::new(),
        }
    }

    /// The scene for the rail: `rooms` placed in the scene's own order (Claude, Codex, Grok,
    /// Antigravity, DeepSeek, Gemini, then any other), the names of the `recent` turns'
    /// providers (one not set up or unknown counts for the first ready provider), and the
    /// provider answering `live`.
    pub fn from_rooms(rooms: &[ProviderRoom], recent: &[Arc<str>], live: Option<&str>) -> Self {
        let recent = &recent[recent.len().saturating_sub(RECENT_TURNS)..];
        let rank = |name: &str| words::SCENE_ORDER.iter().position(|k| k.eq_ignore_ascii_case(name)).unwrap_or(words::SCENE_ORDER.len());
        let mut placed: Vec<&ProviderRoom> = rooms.iter().collect();
        placed.sort_by_key(|room| rank(&room.name));
        let index = |name: &str| placed.iter().position(|room| room.name.eq_ignore_ascii_case(name));
        let first_ready = placed.iter().position(|room| room.used.is_some());
        Self {
            providers: placed.iter().map(|room| Globe { name: room.name.clone(), used: room.used }).collect(),
            recent: recent.iter().filter_map(|name| index(name).filter(|&i| placed[i].used.is_some()).or(first_ready)).collect(),
            live: live.and_then(index),
            workers: Vec::new(),
        }
    }

    /// The design's sample: six providers and twelve recent turns.
    pub fn sample(live: Option<&str>) -> Self {
        Self::from_spec(words::SAMPLE_PROVIDERS, &words::SAMPLE_RECENT, live)
    }

    /// Whether the scene is the planner view.
    pub fn planning(&self) -> bool {
        self.live.is_some() && !self.workers.is_empty()
    }
}

/// The block's sentences, pure.
pub mod words {
    use super::{RoutingModel, WorkerState};

    /// The order providers are placed round the scene.
    pub const SCENE_ORDER: [&str; 6] = ["Claude", "Codex", "Grok", "Antigravity", "DeepSeek", "Gemini"];
    /// The design's sample providers.
    pub const SAMPLE_PROVIDERS: &str = "claude:86,codex:61,grok:-,antigravity:34,deepseek:-,gemini:18";
    /// The design's sample of recent turns, oldest first.
    pub const SAMPLE_RECENT: [&str; 12] =
        ["codex", "claude", "claude", "gemini", "claude", "codex", "antigravity", "claude", "claude", "codex", "claude", "claude"];

    /// A provider's name from its key.
    pub fn name_of(key: &str) -> String {
        match key {
            "claude" => "Claude".into(),
            "codex" => "Codex".into(),
            "grok" => "Grok".into(),
            "antigravity" => "Antigravity".into(),
            "deepseek" => "DeepSeek".into(),
            "gemini" => "Gemini".into(),
            other => other.into(),
        }
    }

    /// What a worker's state reads as beside its brief.
    pub fn worker_word(state: WorkerState) -> &'static str {
        match state {
            WorkerState::Running => "working",
            WorkerState::Done => "done",
            WorkerState::Failed => "failed",
        }
    }

    /// A brief cut to fit beside its worker: at most 18 characters.
    pub fn short_brief(brief: &str) -> String {
        if brief.chars().count() > 18 {
            brief.chars().take(17).chain(['…']).collect()
        } else {
            brief.to_owned()
        }
    }

    /// The label row's right side: the live turn (alert) or the hint to drag (muted).
    pub fn status(model: &RoutingModel, scene_shown: bool) -> Option<(String, bool)> {
        let running = model.workers.iter().filter(|w| w.state == WorkerState::Running).count();
        let live = model.live.and_then(|i| model.providers.get(i));
        if model.planning() && running > 0 {
            Some((format!("● {running} {} running", if running == 1 { "worker" } else { "workers" }), true))
        } else if let Some(p) = live {
            Some((format!("● {} answering", p.name), true))
        } else {
            scene_shown.then(|| ("Drag to turn".to_owned(), false))
        }
    }

    /// The line under the scene: the workers by state, or where the recent turns went.
    pub fn counts(model: &RoutingModel) -> String {
        if model.planning() {
            let mut line = format!("{} workers", model.workers.len());
            for (state, word) in [(WorkerState::Running, "running"), (WorkerState::Done, "done"), (WorkerState::Failed, "failed")] {
                let n = model.workers.iter().filter(|w| w.state == state).count();
                if n > 0 {
                    line.push_str(&format!(" · {n} {word}"));
                }
            }
            return line;
        }
        if model.recent.is_empty() {
            return "No turns yet".to_owned();
        }
        // Tally in order of first appearance, then most first (a stable sort keeps ties in that order).
        let mut tally: Vec<(usize, usize)> = Vec::new();
        for &i in &model.recent {
            match tally.iter_mut().find(|(p, _)| *p == i) {
                Some((_, n)) => *n += 1,
                None => tally.push((i, 1)),
            }
        }
        tally.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
        let parts: Vec<String> =
            tally.iter().filter_map(|(i, n)| model.providers.get(*i).map(|p| format!("{} {n}", p.name))).collect();
        match model.recent.len() {
            1 => format!("Last turn: {}", parts.join(" · ")),
            n => format!("Last {n} turns: {}", parts.join(" · ")),
        }
    }
}

// ---------------------------------------------------------------------------------------
// The scene
// ---------------------------------------------------------------------------------------

pub(super) const INK: u8 = 0;
pub(super) const FAINT: u8 = 1;
pub(super) const ACCENT: u8 = 2;
const DEEP: u8 = 3;
/// The muted ink (phase names).
pub(super) const MUTED: u8 = 4;

/// The scene's palette from the theme: ink, faint, the accent (the alert red on dark, the
/// critical red on light) and the deep red both use.
pub(super) fn palette(t: &Waffle) -> Vec<Hsla> {
    let deep = Waffle::new(Mode::Light).crit;
    let accent = if t.mode == Mode::Dark { t.alert } else { deep };
    vec![t.ink, t.faint, accent, deep, t.muted]
}

const SEED: u64 = 7;
/// The span phases are drawn from: the mocks' 6.28, kept exact because the colours compare
/// phases against fixed thresholds.
#[allow(clippy::approx_constant)]
const PHASES: f32 = 6.28;
const RING: f32 = 7.2;
const FACING: f32 = 0.42;
const SKEW: f32 = 0.3;
const YOU: Vec3 = Vec3::new(0.0, 0.6, 0.0);
const PLANNER: Vec3 = Vec3::new(0.0, 1.2, 0.0);
const ORBIT: f32 = 5.6;
const LOOK_AT: Vec3 = Vec3::new(0.0, 1.2, 0.0);
const FOG: Fog = Fog { near: 1.5, span: 34.0, floor: 0.25 };
/// How long the live turn's sheaf takes to reach its provider, in seconds.
const LAUNCH: f32 = 1.4;
/// Radians the scene turns per pixel dragged.
const DRAG: f32 = 0.008;

/// Dust round a centre: offsets, sizes and phases.
#[derive(Default)]
struct Cloud {
    p: Vec<Vec3>,
    s: Vec<f32>,
    ph: Vec<f32>,
}

impl Cloud {
    fn push(&mut self, p: Vec3, s: f32, ph: f32) {
        self.p.push(p);
        self.s.push(s);
        self.ph.push(ph);
    }
}

#[derive(Clone, Copy)]
struct Strand {
    lift: f32,
    side: f32,
    end: Vec3,
    ph: f32,
    speed: f32,
}

struct Body {
    at: Vec3,
    r: f32,
    used: Option<u8>,
    swarm: Cloud,
    name: Arc<str>,
    value: Value,
}

struct Bundle {
    to: usize,
    recency: f32,
    strands: Vec<Strand>,
}

struct Orbiter {
    state: WorkerState,
    dust: Cloud,
    strands: Vec<Strand>,
    brief: Arc<str>,
    word: Arc<str>,
}

#[derive(Clone)]
enum Value {
    Number(Arc<str>),
    Word(Arc<str>),
}

/// Text the scene paints every frame, shaped once.
struct Words {
    you: Arc<str>,
    pct: Arc<str>,
    planner: Arc<str>,
}

/// The geometry for one model: everything random is drawn here, once.
struct Geometry {
    bodies: Vec<Body>,
    dust: Points,
    dust_base: Vec<f32>,
    dust_tw: Vec<f32>,
    filaments: Points,
    bundles: Vec<Bundle>,
    live: Vec<Strand>,
    orbiters: Vec<Orbiter>,
    pswarm: Cloud,
    globe: Vec<Vec3>,
    ghost: Vec<Vec3>,
}

impl Geometry {
    /// Builds the scene for `model`, drawing from the seed in the mocks' order.
    fn build(model: &RoutingModel, dark: bool) -> Self {
        let mut rnd = Seeded::new(SEED);
        let n = model.providers.len().max(1) as f32;
        let mut bodies: Vec<Body> = model
            .providers
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let a = FACING + PI + PI / n + SKEW + (i as f32 / n) * PI * 2.0;
                let used = p.used.map_or(0.0, |u| f32::from(u.min(100)));
                Body {
                    at: Vec3::new(a.sin() * RING, 1.8 + (i as f32 * 2.4 + 0.6).sin() * 0.9, a.cos() * RING),
                    r: 0.95 + used / 100.0 * 0.75,
                    used: p.used,
                    swarm: Cloud::default(),
                    name: p.name.clone(),
                    value: match p.used {
                        Some(u) => Value::Number(u.to_string().into()),
                        // No room to read: signed out, out of balance or not set up alike,
                        // so the word Usage uses for all of them.
                        None => Value::Word("not usable".into()),
                    },
                }
            })
            .collect();

        // Deep field: dust in a flattened disc, a few brighter grains, some warm.
        let mut dust = Points::with_capacity(3200);
        let (mut dust_base, mut dust_tw) = (Vec::with_capacity(3200), Vec::with_capacity(3200));
        let field = if dark { 0.85 } else { 0.5 };
        for _ in 0..3200 {
            let a = rnd.rnd() * std::f64::consts::PI * 2.0;
            let d = 2.0 + rnd.rnd().powf(0.6) * 17.0;
            let p = Vec3::new((a.cos() * d) as f32, (rnd.gauss() * 2.4 + 1.0) as f32, (a.sin() * d) as f32);
            let s = if rnd.rnd() < 0.06 { 2.2 } else { 0.7 + rnd.unit() };
            let tw = rnd.unit() * PHASES;
            let warm = rnd.rnd() < 0.1;
            dust.push(p, s, field, if warm { ACCENT } else { INK }, false);
            dust_base.push(field);
            dust_tw.push(tw);
        }
        // Filaments: faint dotted threads from you out into the field, 70 dots each.
        let mut filaments = Points::with_capacity(300 * 70);
        let thread = if dark { 0.3 } else { 0.16 };
        for _ in 0..300 {
            let end = dust.at((rnd.rnd() * dust.len() as f64) as usize);
            for s in 1..=70 {
                let u = s as f32 / 70.0;
                filaments.push(YOU.lerp(end, u), 0.7, thread * (1.0 - u * 0.75), INK, false);
            }
        }
        // Swarms: denser the more a provider is used and routed to.
        for (i, body) in bodies.iter_mut().enumerate() {
            let turns = model.recent.iter().filter(|&&r| r == i).count();
            let count = match body.used {
                Some(u) => 500 + turns * 160 + usize::from(u.min(100)) * 6,
                None => 90,
            };
            for _ in 0..count {
                let v = Vec3::new(rnd.normal(), rnd.normal() * 0.8, rnd.normal());
                let d = body.r * (1.35 + rnd.normal().abs() * 0.8);
                let l = v.length();
                let v = if l > 0.0 { v * (d / l) } else { v * d };
                body.swarm.push(v, 0.5 + rnd.unit() * 0.9, rnd.unit() * PHASES);
            }
        }
        // Bundles: each recent turn a sheaf of strands, more strands the more recent.
        let total = model.recent.len();
        let bundles = model
            .recent
            .iter()
            .enumerate()
            .filter(|(_, &to)| to < bodies.len())
            .map(|(j, &to)| {
                let recency = (j + 1) as f32 / total as f32;
                let r = bodies[to].r;
                let count = 14 + (recency * 22.0).round() as usize;
                let strands = (0..count)
                    .map(|_| Strand {
                        lift: 3.0 + j as f32 * 0.32 + rnd.normal() * 0.5,
                        side: rnd.normal() * 0.55,
                        end: Vec3::new(rnd.normal() * r * 0.35, rnd.normal() * r * 0.35, rnd.normal() * r * 0.35),
                        ph: rnd.unit(),
                        speed: 0.18 + rnd.unit() * 0.14,
                    })
                    .collect();
                Bundle { to, recency, strands }
            })
            .collect();
        let live = (0..150)
            .map(|_| Strand {
                lift: 3.0 + total as f32 * 0.32 + rnd.normal() * 0.7,
                side: rnd.normal() * 0.9,
                end: Vec3::new(rnd.normal() * 0.35, rnd.normal() * 0.35, rnd.normal() * 0.35),
                ph: rnd.unit(),
                speed: 0.35 + rnd.unit() * 0.3,
            })
            .collect();
        // The planner's workers, then the planner's own swarm.
        let orbiters = model
            .workers
            .iter()
            .map(|w| {
                let running = w.state == WorkerState::Running;
                let mut dust = Cloud::default();
                for _ in 0..if running { 220 } else { 120 } {
                    let v = Vec3::new(rnd.normal(), rnd.normal() * 0.8, rnd.normal()).normalized();
                    let d = 0.35 + rnd.normal().abs() * 0.35;
                    dust.push(v * d, 0.5 + rnd.unit() * 0.9, rnd.unit() * PHASES);
                }
                let strands = (0..if running { 40 } else { 1 })
                    .map(|_| {
                        let lift = if running { 0.6 + rnd.normal() * 0.3 } else { 0.5 };
                        let side = if running { rnd.normal() * 0.35 } else { 0.0 };
                        Strand { lift, side, end: Vec3::ZERO, ph: rnd.unit(), speed: 0.3 + rnd.unit() * 0.25 }
                    })
                    .collect();
                Orbiter {
                    state: w.state,
                    dust,
                    strands,
                    brief: words::short_brief(&w.brief).into(),
                    word: words::worker_word(w.state).into(),
                }
            })
            .collect();
        let mut pswarm = Cloud::default();
        for _ in 0..700 {
            let v = Vec3::new(rnd.normal(), rnd.normal() * 0.8, rnd.normal()).normalized();
            let d = 1.5 * (1.3 + rnd.normal().abs() * 0.7);
            pswarm.push(v * d, 0.5 + rnd.unit() * 0.9, rnd.unit() * PHASES);
        }
        Self {
            bodies,
            dust,
            dust_base,
            dust_tw,
            filaments,
            bundles,
            live,
            orbiters,
            pswarm,
            globe: golden_sphere(100),
            ghost: golden_sphere(56),
        }
    }
}

/// A point on a strand from `from` to `to` at `u` (0 to 1): a quadratic arc lifted by the
/// strand's lift, bulging sideways mid-flight, fanning to its own end near the target.
#[inline]
fn strand_point(from: Vec3, to: Vec3, s: &Strand, u: f32, from_you: bool) -> Vec3 {
    let k = 1.0 - u;
    let (dx, dz) = (to.x - from.x, to.z - from.z);
    let l = dx.hypot(dz);
    let l = if l > 0.0 { l } else { 1.0 };
    let (nx, nz) = (-dz / l, dx / l);
    let bulge = (PI * u).sin() * s.side;
    let e = s.end * (u * u);
    let lift = if from_you { s.lift } else { from.y + s.lift };
    Vec3::new(
        from.x * k + to.x * u + nx * bulge + e.x,
        from.y * k * k + 2.0 * k * u * lift + u * u * to.y + e.y,
        from.z * k + to.z * u + nz * bulge + e.z,
    )
}

/// Type sizes: the full panel, or the rail.
struct Type {
    name: f32,
    num: f32,
    pct: f32,
    off: f32,
    you: f32,
}

const FULL: Type = Type { name: 15.0, num: 22.0, pct: 12.0, off: 15.0, you: 11.0 };
const RAIL: Type = Type { name: 11.0, num: 16.0, pct: 9.0, off: 11.0, you: 9.0 };

/// The routing constellation as a [`Scene`].
pub struct RoutingScene {
    model: RoutingModel,
    dark: bool,
    geo: Geometry,
    words: Words,
    spin: Spin,
    drag: f32,
    /// Where a drag last was, while the button is held.
    grabbed: Option<f32>,
    /// Scene time the live turn started, if one is live.
    live_since: Option<f32>,
    /// The last frame's scene time.
    now: f32,
    // Per-frame buffers, reused.
    depths: Vec<f32>,
    order: Vec<u32>,
    body_order: Vec<u32>,
    /// The draw lists the field's extra threads fill.
    spare: depth::application::parallel::Spare,
}

impl RoutingScene {
    /// A scene for `model` in a dark or light theme.
    pub fn new(model: RoutingModel, dark: bool) -> Self {
        let geo = Geometry::build(&model, dark);
        let live_since = model.live.map(|_| 0.0);
        Self {
            model,
            dark,
            geo,
            words: Words { you: "YOU".into(), pct: "%".into(), planner: "PLANNER".into() },
            spin: Spin::at(0.0),
            drag: 0.0,
            grabbed: None,
            live_since,
            now: 0.0,
            depths: Vec::with_capacity(128),
            order: Vec::with_capacity(128),
            body_order: Vec::with_capacity(8),
            spare: Default::default(),
        }
    }

    /// Shows `model` (rebuilding the geometry only when what it is built from changed) in a
    /// dark or light theme; true when anything it shows changed.
    pub fn set(&mut self, model: &RoutingModel, dark: bool) -> bool {
        if model.live != self.model.live {
            self.live_since = model.live.map(|_| self.now);
        }
        let rebuild = dark != self.dark
            || model.providers != self.model.providers
            || model.recent != self.model.recent
            || model.workers != self.model.workers;
        if rebuild {
            self.geo = Geometry::build(model, dark);
            self.dark = dark;
        }
        let changed = rebuild || *model != self.model;
        if *model != self.model {
            self.model = model.clone();
        }
        changed
    }

    /// Turns the scene by hand, `dx` pixels.
    pub fn drag(&mut self, dx: f32) {
        self.drag += dx * DRAG;
    }

    fn camera(&self, w: f32, h: f32, t: f32, yaw: f32, plan: bool) -> (Camera, f32, bool) {
        let s = h / 800.0;
        let small = s < 0.5;
        let dist = if plan { 14.0 } else { 17.5 } - t.min(8.0) * 0.15;
        let height = if plan { 6.0 } else { 6.8 } * if small { 1.7 } else { 1.0 };
        let eye = Vec3::new(yaw.sin() * dist, height, yaw.cos() * dist);
        let fit = h.min(w / 1.25);
        let focal = fit * if s < 0.7 { 1.0 } else { 1.3 };
        (Camera::look_at(eye, LOOK_AT, focal, (w / 2.0, h * 0.54)), fit / 800.0, small)
    }
}

/// The per-frame values every part of the scene reads.
struct Ctx<'a> {
    lens: Lens,
    t: f32,
    turn: f32,
    small: bool,
    ks: f32,
    ak: f32,
    dark: bool,
    w: f32,
    ty: &'a Type,
}

impl Scene for RoutingScene {
    fn busy(&self) -> bool {
        self.model.live.is_some()
    }

    fn draw(&mut self, frame: Frame, measure: &mut dyn Measure, out: &mut DrawList) {
        let (w, h, t) = (frame.width, frame.height, frame.t);
        if w < 1.0 || h < 1.0 {
            return;
        }
        let live = self.model.live.filter(|&i| i < self.geo.bodies.len());
        let yaw = if frame.still {
            FACING + t * REST
        } else {
            self.spin.advance(frame.dt, live.is_some());
            FACING + self.spin.angle()
        } + self.drag;
        if live.is_some() && self.live_since.is_none() {
            self.live_since = Some(t);
        }
        self.now = t;
        let turn = if frame.still { t } else { (t - self.live_since.unwrap_or(t)).max(0.0) };
        let plan = self.model.planning() && live.is_some();
        let (camera, ks, small) = self.camera(w, h, t, yaw, plan);
        let ak = if small { if self.dark { 0.55 } else { 0.85 } } else { 1.0 };
        let mut lens = Lens::new(camera, FOG, 19.0 * ks * if small { 1.5 } else { 1.0 });
        lens.clip_x = Some((-8.0, w + 8.0));
        lens.clip_y = Some((-8.0, h + 8.0));
        let ctx = Ctx {
            lens,
            t,
            turn,
            small,
            ks,
            ak,
            dark: self.dark,
            w,
            ty: if small { &RAIL } else { &FULL },
        };
        let light = if self.dark { Blend::Add } else { Blend::Over };
        out.set_blend(light);
        self.field(&ctx, !plan, out);
        if plan {
            self.planner(&ctx, live.unwrap_or(0), measure, out);
        } else {
            self.routes(&ctx, live, measure, out);
        }
    }
}

impl RoutingScene {
    /// The deep field, twinkling, and (outside the planner view) the filaments from you.
    fn field(&mut self, c: &Ctx, filaments: bool, out: &mut DrawList) {
        let geo = &mut self.geo;
        let (base, twinkle) = (&geo.dust_base, &geo.dust_tw);
        parallel::fill(&mut geo.dust.alpha, |i| base[i] * (0.75 + 0.25 * (c.t * 1.3 + twinkle[i]).sin()) * c.ak);
        parallel::render(&c.lens, &geo.dust, out, &mut self.spare);
        if filaments {
            if c.ak == 1.0 {
                parallel::render(&c.lens, &geo.filaments, out, &mut self.spare);
            } else {
                for i in 0..geo.filaments.len() {
                    c.lens.dot(geo.filaments.at(i), geo.filaments.size[i], geo.filaments.alpha[i] * c.ak, INK, out);
                }
            }
        }
    }

    fn routes(&mut self, c: &Ctx, live: Option<usize>, measure: &mut dyn Measure, out: &mut DrawList) {
        let geo = &self.geo;
        let (t, small) = (c.t, c.small);
        let launch = (c.turn / LAUNCH).min(1.0);
        let launch_ease = 1.0 - (1.0 - launch).powi(3);
        let dim = if live.is_some() { 0.6 } else { 1.0 };
        // Older turns: sheaves of strands, dots drifting toward their provider.
        for b in &geo.bundles {
            let p = &geo.bodies[b.to];
            let hot = live == Some(b.to);
            let ink = if p.used.is_some_and(|u| u >= 80) { ACCENT } else { INK };
            let base = (0.14 + 0.55 * b.recency)
                * if hot { 1.0 } else { dim }
                * if c.dark { 1.0 } else { 0.9 }
                * if small { 0.8 } else { 1.0 };
            let size = 0.6 + 0.5 * b.recency;
            for s in &b.strands {
                let flow = s.ph + t * s.speed * 0.25;
                for k in 0..80 {
                    let u = 1.0 - (1.0 - (k as f32 / 80.0 + flow).fract()).powf(1.7);
                    let a = base * (0.4 + 0.6 * (PI * u).sin().max(0.0).powf(0.3));
                    c.lens.dot(strand_point(YOU, p.at, s, u, true), size, a, ink, out);
                }
            }
        }
        // The live turn: a dense accent stream, launched from you, then pouring in.
        if let Some(l) = live {
            let to = geo.bodies[l].at;
            let k_small = if small { 0.75 } else { 1.0 };
            for s in &geo.live {
                let reach = (launch_ease * (1.1 - s.ph * 0.25)).min(1.0);
                let flow = s.ph + t * s.speed;
                for k in 0..90 {
                    let u = (k as f32 / 90.0 + flow).fract() * reach;
                    let head = (u / reach.max(0.001)).powi(6);
                    let ink = if k % 3 == 0 { DEEP } else { ACCENT };
                    c.lens.dot(strand_point(YOU, to, s, u, true), 0.7 + head * 1.6, (0.45 + head * 0.5) * k_small, ink, out);
                }
                // A bright head while the sheaf is still on its way.
                if reach < 1.0 {
                    c.lens.dot(strand_point(YOU, to, s, reach, true), 2.6, 0.9, ACCENT, out);
                }
            }
        }
        // Swarms and globes, far to near.
        self.depths.clear();
        self.depths.extend(geo.bodies.iter().map(|b| c.lens.camera.project(b.at).map_or(f32::MAX, |q| q.z)));
        back_to_front(&self.depths, &mut self.body_order);
        for oi in 0..self.body_order.len() {
            let i = self.body_order[oi] as usize;
            let p = &self.geo.bodies[i];
            let hot = live == Some(i);
            let arrive = if hot { (launch - 0.7).max(0.0) / 0.3 } else { 0.0 };
            let pulse = if hot {
                1.0 + 0.12 * (c.turn * 5.0).sin() * (c.turn / LAUNCH).min(1.0) + arrive * 0.15 * (1.0 - arrive) * 4.0
            } else {
                1.0
            };
            let spin = t * 0.3 + p.at.x;
            let k = if p.used.is_some() { if hot { 1.0 } else { dim + 0.15 } } else { 0.5 };
            let busy = p.used.is_some_and(|u| u >= 80);
            let base = if c.dark { 0.75 } else { 0.45 } * k * c.ak;
            let sw = &p.swarm;
            for j in 0..sw.p.len() {
                let ph = sw.ph[j];
                let (sn, cs) = ((spin * 0.6 + ph) * 0.2).sin_cos();
                let v = sw.p[j].turned_y(cs, sn) * pulse;
                let ink = if (hot && ph < 2.6) || (busy && ph < 1.2) { ACCENT } else { INK };
                c.lens.dot(p.at + v, sw.s[j], base * (0.6 + 0.4 * (t * 2.0 + ph).sin()), ink, out);
            }
            let (at, r, used, ready) = (p.at, p.r * pulse, p.used.map_or(0, |u| u.min(100)), p.used.is_some());
            let light = out.mode;
            out.set_blend(Blend::Over);
            self.globe(c, at, r, used, ready, spin, hot, k, out);
            out.set_blend(light);
        }
        // You: a dense little core where every stream starts.
        out.set_blend(Blend::Over);
        if let Some(y) = c.lens.camera.project(YOU) {
            let yr = if small { 0.55 } else { 1.0 };
            let core = if live.is_some() { ACCENT } else { INK };
            for i in 0..90 {
                let a = i as f32 * 2.39996 + t * 0.8;
                let r = (i as f32 / 90.0).sqrt() * 14.0 * yr * (1.0 + 0.15 * (t * 5.0).sin());
                out.dot(y.x + a.cos() * r, y.y + a.sin() * r * 0.7, 1.2, 0.5 * (1.0 - i as f32 / 90.0), core, Mark::Square, 0.0);
            }
            out.dot(y.x, y.y, 14.0 * yr, 0.9, INK, Mark::Ring, if small { 1.0 } else { 1.2 });
            out.dot(y.x, y.y, 6.4 * yr, 1.0, core, Mark::Disc, 0.0);
            let you = self.words.you.clone();
            label(c, measure, out, y.x, y.y + if small { 14.0 } else { 22.0 }, &you, None, INK, 0.75, true, &self.words);
        }
        // Labels: name in the sans, number in the serif.
        for (i, p) in self.geo.bodies.iter().enumerate() {
            let ready = p.used.is_some();
            let anchor = if ready {
                Vec3::new(p.at.x, p.at.y + p.r + if small { 1.0 } else { 0.75 }, p.at.z)
            } else {
                Vec3::new(p.at.x, p.at.y - p.r - if small { 1.3 } else { 0.9 }, p.at.z)
            };
            let Some(q) = c.lens.camera.project(anchor) else { continue };
            let hot = live == Some(i);
            let ink = if hot || p.used.is_some_and(|u| u >= 80) { ACCENT } else { INK };
            let a = if !ready {
                0.5
            } else if hot {
                1.0
            } else if live.is_some() {
                0.7
            } else {
                0.9
            };
            label(c, measure, out, q.x, q.y, &p.name, Some(&p.value), ink, a, false, &self.words);
        }
    }

    /// A provider's 100 waffle dots on a sphere, back to front: filled dots are plan used,
    /// accent past 80; the rest are rings.
    #[allow(clippy::too_many_arguments)]
    fn globe(&mut self, c: &Ctx, at: Vec3, r: f32, used: u8, ready: bool, spin: f32, hot: bool, k: f32, out: &mut DrawList) {
        let pts = if ready { &self.geo.globe } else { &self.geo.ghost };
        let (sn, cs) = spin.sin_cos();
        let to_cam = (c.lens.camera.eye - at).normalized();
        self.depths.clear();
        self.depths.extend(pts.iter().map(|d| -d.turned_y(cs, sn).dot(to_cam)));
        back_to_front(&self.depths, &mut self.order);
        let scale = if ready { 5.2 } else { 3.4 } * c.ks * if c.small { 1.35 } else { 1.0 };
        let shade = if ready { if hot { 1.0 } else { 0.7 + 0.3 * k } } else { 0.5 };
        for &i in &self.order {
            let i = i as usize;
            let v = pts[i].turned_y(cs, sn);
            let Some(q) = c.lens.camera.project(at + v * r) else { continue };
            let facing = v.dot(to_cam);
            let front = 0.35 + 0.65 * (facing + 1.0) / 2.0;
            let size = scale * (19.0 / q.z) * (0.7 + 0.3 * front);
            let filled = ready && i < usize::from(used);
            let ink = if filled && i >= 80 {
                ACCENT
            } else if filled {
                INK
            } else {
                FAINT
            };
            let a = (0.25 + 0.75 * front) * shade * if filled { 1.0 } else { 0.8 };
            let d = size.max(1.2);
            if filled {
                out.dot(q.x, q.y, d, a, ink, Mark::Disc, 0.0);
            } else {
                out.dot(q.x, q.y, d, a * 0.9, ink, Mark::Ring, (size * 0.14).max(0.6));
            }
        }
    }

    fn worker_at(&self, i: usize, t: f32) -> Vec3 {
        let n = self.geo.orbiters.len().max(1) as f32;
        let a = FACING + 0.5 + PI / n + (i as f32 / n) * PI * 2.0 + t * 0.05;
        Vec3::new(a.sin() * ORBIT, PLANNER.y + (i as f32 * 1.7 + 0.4).sin() * 0.7, a.cos() * ORBIT)
    }

    /// The planner view: the planning provider in the middle, each worker on an orbit.
    fn planner(&mut self, c: &Ctx, live: usize, measure: &mut dyn Measure, out: &mut DrawList) {
        let (t, small) = (c.t, c.small);
        // The orbit: a faint dotted ring.
        for i in 0..160 {
            let a = i as f32 / 160.0 * PI * 2.0;
            c.lens.dot(Vec3::new(a.sin() * ORBIT, PLANNER.y, a.cos() * ORBIT), 0.8, 0.5 * c.ak + 0.2, FAINT, out);
        }
        // Links: a running worker a dense accent stream from the planner, a finished one a
        // single dotted line, a failed one a line that turns accent past halfway.
        for (wi, w) in self.geo.orbiters.iter().enumerate() {
            let at = self.worker_at(wi, t);
            for s in &w.strands {
                if w.state == WorkerState::Running {
                    for k in 0..70 {
                        let u = (k as f32 / 70.0 + s.ph + t * s.speed).fract();
                        let head = u.powi(6);
                        let ink = if k % 3 == 0 { DEEP } else { ACCENT };
                        let a = (0.4 + head * 0.5) * if small { 0.8 } else { 1.0 };
                        c.lens.dot(strand_point(PLANNER, at, s, u, false), 0.7 + head * 1.4, a, ink, out);
                    }
                } else {
                    for k in 0..60 {
                        let u = k as f32 / 60.0;
                        let ink = if w.state == WorkerState::Failed && u > 0.5 { ACCENT } else { INK };
                        c.lens.dot(strand_point(PLANNER, at, s, u, false), 0.9, if c.dark { 0.6 } else { 0.5 }, ink, out);
                    }
                }
            }
        }
        // The planner's swarm, warm while it plans.
        let spin = t * 0.3;
        let breathe = 1.0 + 0.06 * (t * 3.0).sin();
        let base = if c.dark { 0.75 } else { 0.45 } * c.ak;
        let ps = &self.geo.pswarm;
        for j in 0..ps.p.len() {
            let ph = ps.ph[j];
            let (sn, cs) = ((spin * 0.6 + ph) * 0.2).sin_cos();
            let v = ps.p[j].turned_y(cs, sn) * breathe;
            let ink = if ph < 2.6 { ACCENT } else { INK };
            c.lens.dot(PLANNER + v, ps.s[j], base * (0.6 + 0.4 * (t * 2.0 + ph).sin()), ink, out);
        }
        // Workers: a cluster each.
        for (wi, w) in self.geo.orbiters.iter().enumerate() {
            let at = self.worker_at(wi, t);
            let hot = w.state != WorkerState::Done;
            let b = if w.state == WorkerState::Running { 1.0 + 0.18 * (t * 4.0 + wi as f32).sin() } else { 1.0 };
            let base = if c.dark { 0.7 } else { 0.5 } * c.ak;
            for j in 0..w.dust.p.len() {
                let ph = w.dust.ph[j];
                let (sn, cs) = ((t * 0.25 + ph) * 0.3).sin_cos();
                let v = w.dust.p[j].turned_y(cs, sn) * b;
                c.lens.dot(at + v, w.dust.s[j], base * (0.6 + 0.4 * (t * 2.0 + ph).sin()), if hot { ACCENT } else { INK }, out);
            }
        }
        let used = self.geo.bodies.get(live).and_then(|p| p.used).map_or(0, |u| u.min(100));
        out.set_blend(Blend::Over);
        self.globe(c, PLANNER, 1.5 * (1.0 + 0.04 * (t * 3.0).sin()), used, true, spin, true, 1.0, out);
        // Worker cores, shaped by state.
        for wi in 0..self.geo.orbiters.len() {
            let Some(q) = c.lens.camera.project(self.worker_at(wi, t)) else { continue };
            let r = if small { 3.2 } else { 5.0 } * (19.0 / q.z * 0.9).max(0.7);
            match self.geo.orbiters[wi].state {
                WorkerState::Running => {
                    let pr = r * 2.2 * (1.0 + 0.15 * (t * 4.0).sin());
                    out.dot(q.x, q.y, pr * 2.0, 0.9, ACCENT, Mark::Ring, 1.2);
                    out.dot(q.x, q.y, r * 2.0, 1.0, ACCENT, Mark::Disc, 0.0);
                }
                WorkerState::Failed => out.dot(q.x, q.y, r, 1.0, ACCENT, Mark::Triangle, 0.0),
                WorkerState::Done => out.dot(q.x, q.y, r * 2.0, 0.95, INK, Mark::Disc, 0.0),
            }
        }
        // Labels: the planner under its globe, each worker's brief and state beside it.
        let name = self.geo.bodies.get(live).map(|p| p.name.clone());
        if let (Some(pq), Some(name)) = (c.lens.camera.project(PLANNER - Vec3::new(0.0, 1.5, 0.0)), name) {
            let y0 = pq.y + if small { 34.0 } else { 56.0 };
            let (cap, big) = if small { (9.0, 12.0) } else { (11.0, 15.0) };
            let planner = self.words.planner.clone();
            let w0 = measure.width(&planner, Face::SansMedium, cap);
            out.text(Text { x: pq.x - w0 / 2.0, y: y0 - if small { 12.0 } else { 16.0 }, text: planner, face: Face::SansMedium, size: cap, ink: FAINT, alpha: 1.0 });
            let w1 = measure.width(&name, Face::SansMedium, big);
            out.text(Text { x: pq.x - w1 / 2.0, y: y0, text: name, face: Face::SansMedium, size: big, ink: ACCENT, alpha: 1.0 });
        }
        let Some(pc) = c.lens.camera.project(PLANNER) else { return };
        let (bs, ws) = if small { (11.0, 12.0) } else { (14.0, 15.0) };
        for wi in 0..self.geo.orbiters.len() {
            let at = self.worker_at(wi, t);
            let Some(q) = c.lens.camera.project(at) else { continue };
            let y = if q.y > pc.y {
                q.y + if small { 20.0 } else { 30.0 }
            } else {
                match c.lens.camera.project(Vec3::new(at.x, at.y + if small { 1.0 } else { 0.9 }, at.z)) {
                    Some(above) => above.y,
                    None => continue,
                }
            };
            let w = &self.geo.orbiters[wi];
            let done = w.state == WorkerState::Done;
            let bw = measure.width(&w.brief, Face::SansMedium, bs);
            let ww = measure.width(&w.word, Face::SerifItalic, ws);
            let x0 = (q.x - (bw + ww + 5.0) / 2.0).min(c.w - bw - ww - 9.0).max(4.0);
            out.text(Text { x: x0, y, text: w.brief.clone(), face: Face::SansMedium, size: bs, ink: INK, alpha: if done { 0.75 } else { 0.95 } });
            out.text(Text { x: x0 + bw + 5.0, y, text: w.word.clone(), face: Face::SerifItalic, size: ws, ink: if done { FAINT } else { ACCENT }, alpha: 1.0 });
        }
    }
}

/// A label centred on `x` and kept inside the panel: the name, then the number with a small
/// "%" or a word in italics.
#[allow(clippy::too_many_arguments)]
fn label(c: &Ctx, m: &mut dyn Measure, out: &mut DrawList, x: f32, y: f32, name: &Arc<str>, value: Option<&Value>, ink: u8, a: f32, you: bool, words: &Words) {
    let ty = c.ty;
    let name_size = if you { ty.you } else { ty.name };
    let nw = m.width(name, Face::SansMedium, name_size);
    let vw = match value {
        Some(Value::Number(n)) => m.width(n, Face::Serif, ty.num) + ty.pct,
        Some(Value::Word(w)) => m.width(w, Face::SerifItalic, ty.off) + 6.0,
        None => 0.0,
    };
    let x0 = (x - (nw + vw) / 2.0).min(c.w - nw - vw - 6.0).max(4.0);
    out.text(Text { x: x0, y, text: name.clone(), face: Face::SansMedium, size: name_size, ink, alpha: a });
    match value {
        Some(Value::Number(n)) => {
            let numw = m.width(n, Face::Serif, ty.num);
            out.text(Text { x: x0 + nw + 4.0, y: y + 1.0, text: n.clone(), face: Face::Serif, size: ty.num, ink, alpha: a });
            out.text(Text { x: x0 + nw + 5.0 + numw, y: y + 1.0, text: words.pct.clone(), face: Face::Serif, size: ty.pct, ink, alpha: a });
        }
        Some(Value::Word(w)) => {
            out.text(Text { x: x0 + nw + 5.0, y, text: w.clone(), face: Face::SerifItalic, size: ty.off, ink: FAINT, alpha: (a + 0.3).min(1.0) });
        }
        None => {}
    }
}

// ---------------------------------------------------------------------------------------
// The view
// ---------------------------------------------------------------------------------------

/// The scene's height in the rail (the design's 250; pass less when the window is short).
pub const RAIL_HEIGHT: f32 = 250.0;
/// The most frames a second the rail's scenes draw: they turn a few degrees a second, so
/// 30 look the same as 120 and cost a quarter of the work.
pub const FPS: u32 = depth::application::AMBIENT_FPS;

/// The moment a still frame shows (the design's settled frame).
pub const STILL_AT: f32 = 6.0;

/// The most recent turns the scene draws, as the design does: each is a sheaf of a few
/// thousand dots, so a long session drawn whole would paint a field of hundreds of thousands.
pub const RECENT_TURNS: usize = 12;

/// The live stage behind a routing block, kept across frames.
pub type RoutingStage = Stage<RoutingScene>;

/// A stage for `model` in theme `t`.
pub fn stage(model: &RoutingModel, t: &Waffle) -> RoutingStage {
    Stage::new(RoutingScene::new(model.clone(), t.mode == Mode::Dark), palette(t), t.desk, STILL_AT).at_most(FPS)
}

/// Just the scene, filling its parent: the stage's canvas, with window-wide drag to turn.
pub fn scene(stage: &Entity<RoutingStage>, model: &RoutingModel, t: &Waffle, look: Look, cx: &mut App) -> AnyElement {
    let still = look == Look::Still;
    let dark = t.mode == Mode::Dark;
    let (pal, ground) = (palette(t), t.desk);
    let dragging = stage.update(cx, |s, _| {
        if s.scene_mut().set(model, dark) {
            s.wake();
        }
        s.set_palette(pal, ground);
        s.set_still(still);
        s.scene().grabbed.is_some()
    });
    let down = stage.clone();
    let follow = dragging.then(|| {
        let moving = stage.downgrade();
        let ending = stage.downgrade();
        gpui::canvas(
            |_, _, _| (),
            move |_, (), window, _| {
                window.set_window_cursor_style(gpui::CursorStyle::ClosedHand);
                let moving = moving.clone();
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                    if !phase.bubble() {
                        return;
                    }
                    let x = waffle::unzoomed(f32::from(e.position.x));
                    let held = e.pressed_button == Some(MouseButton::Left);
                    let changed = moving
                        .update(cx, |s, _| {
                            let turned = s.scene_mut().pull(x, held);
                            if turned {
                                s.wake();
                            }
                            turned || !held
                        })
                        .unwrap_or(false);
                    if changed {
                        window.refresh();
                    }
                });
                let ending = ending.clone();
                window.on_mouse_event(move |e: &gpui::MouseUpEvent, phase, window, cx| {
                    if phase.bubble() && e.button == MouseButton::Left {
                        let _ = ending.update(cx, |s, _| s.scene_mut().release());
                        window.refresh();
                    }
                });
            },
        )
        .absolute()
        .size_0()
    });
    div()
        .id("routing-scene")
        .relative()
        .size_full()
        .when(!dragging, |d| d.cursor_grab())
        .when(dragging, |d| d.cursor_grabbing())
        .on_mouse_down(MouseButton::Left, move |e: &MouseDownEvent, window, cx| {
            cx.stop_propagation();
            down.update(cx, |s, _| {
                s.scene_mut().grab(waffle::unzoomed(f32::from(e.position.x)));
                s.wake();
            });
            window.refresh();
        })
        .child(stage::view(stage, cx))
        .children(follow)
        .into_any_element()
}

impl RoutingScene {
    fn grab(&mut self, x: f32) {
        self.grabbed = Some(x);
    }

    fn release(&mut self) {
        self.grabbed = None;
    }

    /// Follows a drag; true when the scene turned.
    fn pull(&mut self, x: f32, held: bool) -> bool {
        match (self.grabbed, held) {
            (Some(from), true) => {
                self.drag(x - from);
                self.grabbed = Some(x);
                true
            }
            _ => {
                self.grabbed = None;
                false
            }
        }
    }
}

/// The rail's "Routing" block: the label row, the scene set into the rail on the desk tone
/// (`height` tall, 8 px wider than the column on each side), and the line of counts.
/// The scene's state lives in the window under `id`.
pub fn routing(id: &'static str, model: &RoutingModel, look: Look, height: f32, t: &Waffle, window: &mut Window, cx: &mut App) -> AnyElement {
    let planning = model.planning();
    let mut label = div().flex().items_baseline().child(tracked("Routing", 11.0, 0.66, t.muted).font_weight(FontWeight::SEMIBOLD));
    if planning {
        label = label.child(div().text_size(px(11.0)).font_weight(FontWeight::MEDIUM).text_color(t.muted).child(" · planning"));
    }
    let status = words::status(model, look != Look::Off)
        .map(|(text, alert)| div().text_size(px(11.0)).text_color(if alert { t.alert } else { t.muted }).child(SharedString::from(text)));
    let head = div().flex().line_height(px(16.0)).justify_between().items_baseline().gap(px(8.0)).child(label).children(status);
    let mut block = div().flex().flex_col().gap(px(8.0)).child(head);
    if look != Look::Off {
        let holder = window.use_keyed_state(id, cx, |_, _| None::<Entity<RoutingStage>>);
        let existing = holder.read(cx).clone();
        let stage = match existing {
            Some(stage) => stage,
            None => {
                let created = cx.new(|_| stage(model, t));
                holder.update(cx, |h, _| *h = Some(created.clone()));
                created
            }
        };
        let inner = scene(&stage, model, t, look, cx);
        block = block.child(
            div().h(px(height)).mx(px(-8.0)).overflow_hidden().bg(t.desk).border_w(1.0).border_color(t.rule).rounded(px(10.0)).child(inner),
        );
    }
    block
        .child(div().text_size(px(12.0)).line_height(px(16.0)).text_color(t.muted).child(SharedString::from(words::counts(model))))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixed;
    impl Measure for Fixed {
        fn width(&mut self, text: &str, _: Face, size: f32) -> f32 {
            text.chars().count() as f32 * size * 0.5
        }
    }

    fn frame(t: f32) -> Frame {
        Frame { width: 1280.0, height: 800.0, t, dt: 1.0 / 60.0, still: true }
    }

    #[test]
    fn spec_maps_missing_turns_to_the_first_ready_provider() {
        let m = RoutingModel::from_spec("grok:-,claude:64,codex:31", &["gemini", "codex", "grok"], Some("codex"));
        assert_eq!(m.recent, vec![1, 2, 1]);
        assert_eq!(m.live, Some(2));
        assert_eq!(m.providers[0].used, None);
        assert_eq!(&*m.providers[1].name, "Claude");
    }

    #[test]
    fn words_for_the_sample() {
        let m = RoutingModel::sample(Some("claude"));
        assert_eq!(words::counts(&m), "Last 12 turns: Claude 7 · Codex 3 · Gemini 1 · Antigravity 1");
        assert_eq!(words::status(&m, true), Some(("● Claude answering".into(), true)));
        let idle = RoutingModel::sample(None);
        assert_eq!(words::status(&idle, true), Some(("Drag to turn".into(), false)));
        assert_eq!(words::status(&idle, false), None);
        assert_eq!(words::counts(&RoutingModel::default()), "No turns yet");
    }

    #[test]
    fn words_for_the_planner() {
        let mut m = RoutingModel::sample(Some("claude"));
        m.workers = vec![
            Worker { state: WorkerState::Running, brief: "appearance".into() },
            Worker { state: WorkerState::Done, brief: "thresholds".into() },
            Worker { state: WorkerState::Failed, brief: "tests".into() },
        ];
        assert_eq!(words::counts(&m), "3 workers · 1 running · 1 done · 1 failed");
        assert_eq!(words::status(&m, true), Some(("● 1 worker running".into(), true)));
        assert_eq!(words::short_brief("a brief that runs long"), "a brief that runs…");
    }

    #[test]
    fn the_same_model_draws_the_same_frame() {
        let draw = || {
            let mut scene = RoutingScene::new(RoutingModel::sample(Some("claude")), true);
            let mut out = DrawList::default();
            scene.draw(frame(0.9), &mut Fixed, &mut out);
            out
        };
        let (a, b) = (draw(), draw());
        assert!(a.len() > 20_000, "{}", a.len());
        assert_eq!((a.x, a.y, a.alpha), (b.x, b.y, b.alpha));
    }

    #[test]
    fn idle_has_no_stream_and_labels_every_provider() {
        let mut scene = RoutingScene::new(RoutingModel::sample(None), true);
        let mut out = DrawList::default();
        scene.draw(frame(5.0), &mut Fixed, &mut out);
        assert!(!out.ink.contains(&DEEP));
        // Six names, four numbers with "%", two "not usable", and YOU.
        assert_eq!(out.texts.len(), 6 + 4 * 2 + 2 + 1);
    }

    #[test]
    fn planner_view_draws_workers() {
        let mut m = RoutingModel::sample(Some("claude"));
        m.workers = vec![Worker { state: WorkerState::Failed, brief: "tests".into() }];
        let mut scene = RoutingScene::new(m, false);
        let mut out = DrawList::default();
        scene.draw(frame(6.0), &mut Fixed, &mut out);
        assert!(out.mark.contains(&Mark::Triangle));
        assert!(out.texts.iter().any(|t| &*t.text == "PLANNER"));
    }

    #[test]
    fn rebuilds_only_when_the_geometry_changes() {
        let m = RoutingModel::sample(None);
        let mut scene = RoutingScene::new(m.clone(), true);
        let before = scene.geo.dust.x.as_ptr();
        let mut live = m.clone();
        live.live = Some(0);
        scene.set(&live, true);
        assert_eq!(scene.geo.dust.x.as_ptr(), before);
        scene.set(&m, false);
        assert_ne!(scene.geo.dust.x.as_ptr(), before);
    }

    #[test]
    fn a_long_session_draws_only_its_last_turns() {
        let rooms = [ProviderRoom { name: "Claude".into(), used: Some(50), line: "".into() }, ProviderRoom { name: "Codex".into(), used: Some(20), line: "".into() }];
        let recent: Vec<Arc<str>> = (0..150).map(|i| Arc::from(if i < 140 { "Claude" } else { "Codex" })).collect();
        let m = RoutingModel::from_rooms(&rooms, &recent, None);
        assert_eq!(m.recent.len(), RECENT_TURNS);
        assert_eq!(words::counts(&m), "Last 12 turns: Codex 10 · Claude 2");
    }

    #[test]
    fn rooms_are_placed_in_the_scenes_order_and_recent_turns_follow_them() {
        let room = |name: &str, used: Option<u8>| ProviderRoom { name: name.into(), line: "".into(), used };
        let rooms = [room("Claude", Some(64)), room("Codex", Some(31)), room("Antigravity", Some(18)), room("DeepSeek", None), room("Grok", None)];
        let recent: Vec<Arc<str>> = ["Codex", "Grok", "Claude"].into_iter().map(Into::into).collect();
        let model = RoutingModel::from_rooms(&rooms, &recent, Some("Codex"));
        let names: Vec<&str> = model.providers.iter().map(|g| &*g.name).collect();
        assert_eq!(names, ["Claude", "Codex", "Grok", "Antigravity", "DeepSeek"]);
        // Grok is not set up: its turn counts for the first ready provider, Claude.
        assert_eq!(model.recent, [1, 0, 0]);
        assert_eq!(model.live, Some(1));
    }
}
