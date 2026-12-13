//! The Usage 3D backdrop (design: "3D · Usage backdrop · dark 86%, light 40%",
//! `Gpu3DIntense.tsx` `usageScene`): behind the top of Usage, thousands of waffle dots drift
//! toward you in depth; as the busiest plan fills, dotted threads sweep across and bend into
//! a hot knot, and warm dots fill from the top. At low use it stays calm. It fades out before
//! the meters. With reduced motion it shows one settled frame.

use depth::application::{Frame, Measure, Scene};
use depth::domain::camera::Camera;
use depth::domain::draw::{Blend, DrawList};
use depth::domain::fog::{Fog, ScreenFade};
use depth::domain::points::{Lens, RingRule};
use depth::domain::seed::Seeded;
use depth::domain::vec3::Vec3;
use depth::interface::stage::{self, Stage};
use gpui::{div, prelude::*, AnyElement, App, Entity, Hsla, Window};
use waffle::px;
use jev_usage_core::ipc::Snapshot;
use waffle::{Mode, Waffle};

/// The backdrop's height: it sits behind the page bar and the hero.
pub const HEIGHT: f32 = 560.0;
/// Its height in a compact window, where the hero is shorter.
pub const COMPACT_HEIGHT: f32 = 520.0;
/// The moment a still frame shows.
pub const STILL_AT: f32 = 6.0;

const INK: u8 = 0;
const ACCENT: u8 = 1;
const SEED: u64 = 5;
const DEPTH: f32 = 40.0;
const KNOT: Vec3 = Vec3::new(-1.0, -3.4, 13.0);
/// The span phases are drawn from: the mocks' 6.28, kept exact so the same seed draws the
/// same picture.
#[allow(clippy::approx_constant)]
const PHASES: f32 = 6.28;

/// How hot the backdrop runs: the busiest plan window's share used, 0 to 1 (0 while nothing
/// is known, as on first run).
pub fn heat(snapshot: Option<&Snapshot>) -> f32 {
    snapshot.and_then(|s| s.headline.as_ref()).map_or(0.0, |h| (f32::from(h.used_bp) / 10_000.0).clamp(0.0, 1.0))
}

struct Grain {
    x: f32,
    y: f32,
    z: f32,
    s: f32,
    hollow: bool,
    r: f32,
    tw: f32,
}

struct Sheaf {
    y0: f32,
    z0: f32,
    bend: f32,
    ph: f32,
    sp: f32,
}

/// The backdrop as a [`Scene`].
pub struct Backdrop {
    heat: f32,
    dark: bool,
    dust: Vec<Grain>,
    knot: Vec<(Vec3, f32, f32)>,
    sheaves: Vec<Sheaf>,
}

impl Backdrop {
    /// A backdrop at `heat` (0 to 1), dark or light; its field drawn from the mocks' seed.
    pub fn new(heat: f32, dark: bool) -> Self {
        let mut rnd = Seeded::new(SEED);
        let dust = (0..4200)
            .map(|_| Grain {
                x: (rnd.unit() - 0.5) * 60.0,
                y: (rnd.unit() - 0.5) * 22.0,
                z: rnd.unit() * DEPTH,
                s: if rnd.rnd() < 0.05 { 2.2 } else { 0.6 + rnd.unit() * 1.1 },
                hollow: rnd.rnd() < 0.3,
                r: rnd.unit(),
                tw: rnd.unit() * PHASES,
            })
            .collect();
        let knot = (0..900)
            .map(|_| {
                let (a, b, c) = (rnd.normal(), rnd.normal() * 0.6, rnd.normal());
                let v = Vec3::new(a * 1.4 * rnd.normal().abs(), b * 1.4 * rnd.normal().abs(), c * 1.4 * rnd.normal().abs());
                (v, 0.5 + rnd.unit(), rnd.unit() * PHASES)
            })
            .collect();
        let sheaves = (0..140)
            .map(|_| Sheaf {
                y0: (rnd.unit() - 0.7) * 10.0,
                z0: 8.0 + rnd.unit() * 26.0,
                bend: rnd.normal(),
                ph: rnd.unit(),
                sp: 0.03 + rnd.unit() * 0.05,
            })
            .collect();
        Self { heat: heat.clamp(0.0, 1.0), dark, dust, knot, sheaves }
    }

    /// Follows the busiest plan and the theme.
    pub fn set(&mut self, heat: f32, dark: bool) -> bool {
        let heat = heat.clamp(0.0, 1.0);
        let changed = heat != self.heat || dark != self.dark;
        self.heat = heat;
        self.dark = dark;
        changed
    }
}

impl Scene for Backdrop {
    fn draw(&mut self, frame: Frame, _: &mut dyn Measure, out: &mut DrawList) {
        let (w, h, t) = (frame.width, frame.height, frame.t);
        if w < 1.0 || h < 1.0 {
            return;
        }
        // Laid out for a 1280 x 420 band; a shorter band shows it at the same depth, a bit closer in.
        let focal = 520.0 * (h / 420.0).clamp(0.55, 1.0);
        let camera = Camera::pinhole(focal, (w / 2.0, h * 0.42));
        let mut lens = Lens::new(camera, Fog { near: 1.4, span: DEPTH, floor: 0.2 }, focal / 26.0);
        lens.disc_from = 1.2;
        lens.ring = Some(RingRule { from: 2.2, min_width: 0.7, share: 0.15 });
        lens.screen = Some(ScreenFade { top: 1.25, per_px: 1.35 / h });
        lens.clip_x = Some((-10.0, w + 10.0));
        lens.clip_y = Some((-10.0, h + 10.0));
        let heat = self.heat;
        let a = if self.dark { 1.0 } else { 0.65 };
        out.set_blend(if self.dark { Blend::Add } else { Blend::Over });
        // Dust drifting toward you; warm from the top as the plan fills.
        for d in &self.dust {
            let z = (d.z - t * 1.6).rem_euclid(DEPTH) + 0.6;
            let Some(q) = camera.project(Vec3::new(d.x, d.y, z)) else { continue };
            let warm = heat * 1.5 - (q.y / h) * 0.9 > 0.35 + d.r * 0.6;
            let alpha = 0.7 * a * (0.7 + 0.3 * (t * 1.5 + d.tw).sin());
            lens.put(q, d.s * 1.6, alpha, if warm { ACCENT } else { INK }, d.hollow, out);
        }
        // Sheaves: dotted threads across the band, pulled toward the knot by the heat.
        let pull_k = heat * heat;
        for s in &self.sheaves {
            for k in 0..200 {
                let u = (k as f32 / 200.0 + s.ph + t * s.sp).fract();
                let x = -34.0 + u * 68.0;
                let pull = pull_k * (-((x - KNOT.x) * (x - KNOT.x)) / 90.0).exp();
                let y = s.y0 + (u * 3.1 + s.bend).sin() * 1.6 + (KNOT.y - s.y0) * pull;
                let z = s.z0 + (KNOT.z - s.z0) * pull;
                lens.dot(Vec3::new(x, y, z), 1.0, (0.22 + 0.6 * pull) * a, if pull > 0.4 { ACCENT } else { INK }, out);
            }
        }
        // The knot: dense, breathing, only as hot as the plan.
        let b = 1.0 + 0.12 * (t * 3.0).sin();
        let knot_alpha = 0.7 * pull_k * a;
        if knot_alpha >= lens.cull * 0.2 {
            let ink = if heat > 0.8 { ACCENT } else { INK };
            for &(v, s, ph) in &self.knot {
                let (sn, cs) = ((t * 0.4 + ph) * 0.3).sin_cos();
                lens.dot(KNOT + v.turned_y(cs, sn) * b, s * 1.4, knot_alpha, ink, out);
            }
        }
    }
}

/// The scene's palette: ink and the accent (the alert red on dark, the critical red on light).
pub fn palette(t: &Waffle) -> Vec<Hsla> {
    vec![t.ink, if t.mode == Mode::Dark { t.alert } else { t.crit }]
}

/// The backdrop behind the top of the Usage page, warmed by the busiest plan in `snapshot`.
/// Place it first in the page's scrolling box: it is absolute, `HEIGHT` tall, and takes no
/// clicks. Its state lives in the window.
pub fn backdrop(snapshot: Option<&Snapshot>, t: &Waffle, window: &mut Window, cx: &mut App) -> AnyElement {
    let (heat, dark) = (heat(snapshot), t.mode == Mode::Dark);
    let holder = window.use_keyed_state("usage-backdrop", cx, |_, _| None::<Entity<Stage<Backdrop>>>);
    let existing = holder.read(cx).clone();
    let stage = match existing {
        Some(stage) => stage,
        None => {
            let created = cx.new(|_| Stage::new(Backdrop::new(heat, dark), palette(t), t.paper, STILL_AT).at_most(depth::application::AMBIENT_FPS));
            holder.update(cx, |h, _| *h = Some(created.clone()));
            created
        }
    };
    let (pal, ground) = (palette(t), t.paper);
    stage.update(cx, |s, _| {
        if s.scene_mut().set(heat, dark) {
            s.wake();
        }
        s.set_palette(pal, ground);
    });
    let compact = waffle::fluid::Class::of(f32::from(waffle::viewport(window).width)) == waffle::fluid::Class::Compact;
    let height = if compact { COMPACT_HEIGHT } else { HEIGHT };
    div().absolute().top_0().left_0().right_0().h(px(height)).child(stage::view(&stage, cx)).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct NoText;
    impl Measure for NoText {
        fn width(&mut self, _: &str, _: depth::domain::draw::Face, _: f32) -> f32 {
            0.0
        }
    }

    fn draw(heat: f32) -> DrawList {
        let mut scene = Backdrop::new(heat, true);
        let mut out = DrawList::default();
        scene.draw(Frame { width: 1280.0, height: 420.0, t: 4.0, dt: 0.0, still: true }, &mut NoText, &mut out);
        out
    }

    #[test]
    fn a_hot_plan_warms_the_field_and_a_cold_one_stays_ink() {
        let hot = draw(0.86);
        let cold = draw(0.0);
        let warm = |l: &DrawList| l.ink.iter().zip(&l.y).filter(|&(&i, &y)| i == ACCENT && y >= 0.0).count();
        assert!(warm(&hot) > 1000, "{}", warm(&hot));
        assert_eq!(warm(&cold), 0);
    }

    #[test]
    fn fades_out_before_the_meters() {
        let list = draw(0.86);
        assert!(list.y.iter().all(|&y| y < 420.0 * 1.25 / 1.35 + 1.0));
    }

    #[test]
    fn heat_reads_the_busiest_window() {
        assert_eq!(heat(None), 0.0);
    }
}
