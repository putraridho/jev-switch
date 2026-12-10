//! Hosts a [`Scene`] in a GPUI canvas: fills the draw list in prepaint, paints it, and asks
//! for the next frame only while the scene moves and motion is not reduced.
//!
//! The stage lives in an `Entity`, so its buffers (the draw list, the shaped labels) are
//! kept from frame to frame: after the first frames, drawing allocates nothing.

use std::time::{Duration, Instant};

use gpui::{canvas, App, Bounds, ContentMask, Entity, Hsla, IntoElement, Pixels, Rgba, Styled, Window};

use crate::application::{Frame, Scene};
use crate::domain::draw::DrawList;
use crate::domain::light::Light;
use crate::interface::painter::Painter;

/// Frame times, averaged, for the stats line (`FLASHBOARD_DEPTH_STATS=1`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Timing {
    /// Frames drawn.
    pub frames: u64,
    /// Mean time spent filling the draw list.
    pub draw: Duration,
    /// Mean time spent painting it.
    pub paint: Duration,
    /// Dots in the last frame.
    pub dots: usize,
}

/// A scene, its buffers and its clock.
pub struct Stage<S: Scene> {
    scene: S,
    list: DrawList,
    painter: Painter,
    light: Light,
    ground: [f32; 3],
    born: Option<Instant>,
    last: Option<Instant>,
    still_at: f32,
    force_still: bool,
    timing: Timing,
    sums: (Duration, Duration, Duration),
    stats: bool,
    /// The shortest time between two frames, when the scene should not run at the display's
    /// rate (a slow turn needs 30 a second, not 120).
    interval: Option<Duration>,
    /// Whether a timer is already waiting to ask for the next frame.
    waiting: bool,
}

impl<S: Scene> Stage<S> {
    /// A stage for `scene` painted in `palette`; `still_at` is the moment (seconds) a still
    /// frame shows when motion is reduced.
    /// `ground` is the colour behind the scene (what adding dots add their light to).
    pub fn new(scene: S, palette: Vec<Hsla>, ground: Hsla, still_at: f32) -> Self {
        Self {
            scene,
            list: DrawList::with_capacity(32_768),
            painter: Painter::new(palette),
            light: Light::new(),
            ground: rgb(ground),
            born: None,
            last: None,
            still_at,
            force_still: false,
            timing: Timing::default(),
            sums: (Duration::ZERO, Duration::ZERO, Duration::ZERO),
            stats: std::env::var_os("FLASHBOARD_DEPTH_STATS").is_some(),
            interval: None,
            waiting: false,
        }
    }

    /// The same stage held to at most `fps` frames a second: between frames nothing runs (a
    /// timer, not the display, asks for the next one). Without it a moving scene draws at
    /// the display's rate.
    pub fn at_most(mut self, fps: u32) -> Self {
        self.interval = Some(Duration::from_secs_f32(1.0 / fps.max(1) as f32));
        self
    }

    /// The same stage with its still frame at `at` seconds.
    pub fn still_at(mut self, at: f32) -> Self {
        self.still_at = at;
        self
    }

    /// The scene, to read.
    pub fn scene(&self) -> &S {
        &self.scene
    }

    /// The scene, to change (a new view model).
    pub fn scene_mut(&mut self) -> &mut S {
        &mut self.scene
    }

    /// Changes the palette and the ground (a theme change).
    pub fn set_palette(&mut self, palette: Vec<Hsla>, ground: Hsla) {
        self.painter.set_palette(palette);
        self.ground = rgb(ground);
    }

    /// Shows the one still frame even when the app does not reduce motion (a still look).
    pub fn set_still(&mut self, still: bool) {
        self.force_still = still;
    }

    /// Frame times so far.
    pub fn timing(&self) -> Timing {
        self.timing
    }

    fn draw(&mut self, bounds: Bounds<Pixels>, still: bool, window: &Window) {
        let started = Instant::now();
        let now = started;
        let born = *self.born.get_or_insert(now);
        let (t, dt) = if still {
            (self.still_at, 0.0)
        } else {
            let dt = self.last.map_or(0.0, |last| now.duration_since(last).as_secs_f32());
            (now.duration_since(born).as_secs_f32(), dt)
        };
        self.last = Some(now);
        let frame = Frame { width: waffle::unzoomed(f32::from(bounds.size.width)), height: waffle::unzoomed(f32::from(bounds.size.height)), t, dt, still };
        self.list.clear();
        {
            let mut measure = self.painter.measure(window);
            self.scene.draw(frame, &mut measure, &mut self.list);
        }
        let lit = Instant::now();
        self.light.run(&mut self.list, self.painter.rgb(), self.ground, frame.width, frame.height);
        self.sums.2 += lit.elapsed();
        self.sums.0 += started.elapsed();
    }

    fn paint(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let started = Instant::now();
        let list = &self.list;
        let painter = &mut self.painter;
        window.with_content_mask(Some(ContentMask { bounds }), |window| painter.paint(list, bounds.origin, window, cx));
        self.sums.1 += started.elapsed();
        self.timing.frames += 1;
        self.timing.dots = self.list.len();
        let n = self.timing.frames as u32;
        self.timing.draw = self.sums.0 / n;
        self.timing.paint = self.sums.1 / n;
        if self.stats && self.timing.frames.is_multiple_of(20) {
            let t = self.timing;
            eprintln!("depth: {} frames, {} dots ({} culled), draw {:?} (light {:?}), paint {:?} (means)", t.frames, t.dots, self.painter.culled(), t.draw, self.sums.2 / n, t.paint);
        }
    }
}

fn rgb(c: Hsla) -> [f32; 3] {
    let c = Rgba::from(c);
    [c.r, c.g, c.b]
}

/// The canvas that shows `stage`, filling its parent. Asks for the next frame while the
/// scene moves, unless the app reduces motion (then it shows the one still frame).
pub fn view<S: Scene>(stage: &Entity<Stage<S>>) -> impl IntoElement {
    let (a, b) = (stage.clone(), stage.clone());
    canvas(
        move |bounds, window, cx| {
            let reduce = cx.reduce_motion();
            a.update(cx, |stage, _| {
                let still = reduce || stage.force_still;
                stage.draw(bounds, still, window)
            });
        },
        move |bounds, (), window, cx| {
            let (moving, wait) = b.update(cx, |stage, cx| {
                stage.paint(bounds, window, cx);
                let wait = stage.interval.filter(|_| !stage.waiting);
                stage.waiting |= wait.is_some();
                (stage.scene.moving() && !stage.force_still, wait)
            });
            if !moving || cx.reduce_motion() {
                b.update(cx, |stage, _| stage.waiting = false);
                return;
            }
            match wait {
                None if b.read(cx).interval.is_some() => {}
                None => window.request_animation_frame(),
                Some(interval) => {
                    let (handle, stage) = (window.window_handle(), b.downgrade());
                    cx.spawn(async move |cx| {
                        cx.background_executor().timer(interval).await;
                        stage.update(cx, |stage, _| stage.waiting = false).ok();
                        handle.update(cx, |_, window, _| window.refresh()).ok();
                    })
                    .detach();
                }
            }
        },
    )
    .size_full()
}
