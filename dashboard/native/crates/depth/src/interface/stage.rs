//! Hosts a [`Scene`] in a GPUI canvas: fills the draw list in prepaint, paints it, and asks
//! for the next frame only while the scene moves and motion is not reduced.
//!
//! The stage lives in an `Entity`, so its buffers (the draw list, the shaped labels) are
//! kept from frame to frame: after the first frames, drawing allocates nothing.
//!
//! A scene moves for [`INTRO`] after it is first shown, for [`SETTLE`] after it is woken, and
//! for as long as it is busy (a live turn, at no more than [`BUSY_FPS`]); then it holds its
//! last frame. A held frame is neither filled nor painted again when the window redraws for
//! something else (typing, a new line of an answer): the stage is a cached view then, and
//! GPUI reuses its last paint, so a screen that shows a scene costs nothing while it sits
//! still, however many dots the scene has. Every moving stage in a window asks for its next frame through one shared
//! timer, so two scenes on screen redraw the window once per frame, not twice.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use gpui::{canvas, AnyElement, App, Bounds, ContentMask, Context, Entity, Hsla, IntoElement, Pixels, Render, Rgba, StyleRefinement, Styled, Window};

use crate::application::{Frame, Scene};
use crate::domain::draw::DrawList;
use crate::domain::light::Light;
use crate::interface::painter::Painter;

/// How long a scene keeps moving after it is first shown: long enough for its intro.
pub const INTRO: Duration = Duration::from_secs(6);

/// How long a scene keeps moving after it was woken ([`Stage::wake`]), unless it is busy:
/// long enough to ease into what changed, short enough that a finished turn goes quiet.
pub const SETTLE: Duration = Duration::from_millis(1500);

/// The most frames a second a scene draws while only its being busy keeps it moving: each
/// frame redraws the whole window, which a streaming answer is redrawing too.
pub const BUSY_FPS: u32 = 15;

thread_local! {
    /// When each window's next shared frame is due, while a timer waits for it.
    static NEXT_FRAME: RefCell<HashMap<gpui::WindowId, Instant>> = RefCell::new(HashMap::new());
}

/// Whether to start a timer for a frame at `due` in `window`: not when one already waits for
/// a frame at or before it.
fn claim_frame(window: gpui::WindowId, due: Instant) -> bool {
    NEXT_FRAME.with(|next| {
        let mut next = next.borrow_mut();
        match next.get(&window) {
            Some(at) if *at <= due => false,
            _ => {
                next.insert(window, due);
                true
            }
        }
    })
}

/// The shared frame of `window` came: the next one is free to claim.
fn frame_came(window: gpui::WindowId, due: Instant) {
    NEXT_FRAME.with(|next| {
        let mut next = next.borrow_mut();
        if next.get(&window) == Some(&due) {
            next.remove(&window);
        }
    });
}

/// The longest step the clock takes between two frames, so a scene woken after a long hold
/// carries on where it stopped instead of jumping.
const MAX_STEP: f32 = 0.1;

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
    /// Until when the scene moves without being busy; `None` before its first frame.
    awake_until: Option<Instant>,
    /// Scene seconds so far: only moving frames advance it.
    clock: f32,
    /// The bounds and stillness the draw list was last filled for.
    drawn: Option<(Bounds<Pixels>, bool)>,
    /// Whether something the drawing depends on changed since the list was filled.
    dirty: bool,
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
            awake_until: None,
            clock: 0.0,
            drawn: None,
            dirty: true,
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
        let ground = rgb(ground);
        if self.painter.palette() != palette.as_slice() || self.ground != ground {
            self.painter.set_palette(palette);
            self.ground = ground;
            self.dirty = true;
        }
    }

    /// Moves the scene again for [`SETTLE`] (what it shows changed, or the person reached for
    /// it), from where it stopped.
    pub fn wake(&mut self) {
        self.awake_until = Some(Instant::now() + SETTLE);
        self.dirty = true;
    }

    /// Whether the scene still moves at `now`: busy, or woken less than [`SETTLE`] ago.
    fn awake(&self, now: Instant) -> bool {
        self.scene.busy() || self.woken(now)
    }

    /// Whether it was shown or woken recently enough to move without being busy.
    fn woken(&self, now: Instant) -> bool {
        self.awake_until.is_none_or(|until| now < until)
    }

    /// The time to wait before the next frame at `now`: the stage's own limit, and no less
    /// than [`BUSY_FPS`] allows while only being busy keeps the scene moving.
    fn frame_wait(&self, now: Instant) -> Option<Duration> {
        let busy_only = (!self.woken(now)).then(|| Duration::from_secs_f32(1.0 / BUSY_FPS as f32));
        match (self.interval, busy_only) {
            (Some(own), Some(busy)) => Some(own.max(busy)),
            (own, busy) => own.or(busy),
        }
    }

    /// Shows the one still frame even when the app does not reduce motion (a still look).
    pub fn set_still(&mut self, still: bool) {
        self.force_still = still;
    }

    /// Whether the frame it showed last is still the one to show at `now`, so nothing need
    /// be filled or painted: the list is drawn for this stillness, nothing it depends on
    /// changed, and the scene is not moving.
    fn holds(&self, now: Instant, reduce_motion: bool) -> bool {
        let still = reduce_motion || self.force_still;
        !self.dirty && self.drawn.is_some_and(|(_, drawn_still)| drawn_still == still) && (still || !self.scene.moving() || !self.awake(now))
    }

    /// Frame times so far.
    pub fn timing(&self) -> Timing {
        self.timing
    }

    fn draw(&mut self, bounds: Bounds<Pixels>, still: bool, window: &Window) {
        let started = Instant::now();
        let now = started;
        self.born.get_or_insert(now);
        self.awake_until.get_or_insert(now + INTRO);
        let moving = !still && self.awake(now);
        if !moving && !self.dirty && self.drawn == Some((bounds, still)) {
            // A held frame: the list already holds it.
            self.last = Some(now);
            return;
        }
        let (t, dt) = if still {
            (self.still_at, 0.0)
        } else if moving {
            let dt = self.last.map_or(0.0, |last| now.duration_since(last).as_secs_f32().min(MAX_STEP));
            self.clock += dt;
            (self.clock, dt)
        } else {
            (self.clock, 0.0)
        };
        self.last = Some(now);
        self.drawn = Some((bounds, still));
        self.dirty = false;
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

/// The stage, filling its parent. Asks for the next frame while the scene moves, unless the
/// app reduces motion (then it shows the one still frame). While the frame holds, the stage
/// is a cached view: GPUI reuses its last paint until the stage changes.
pub fn view<S: Scene>(stage: &Entity<Stage<S>>, cx: &App) -> AnyElement {
    if stage.read(cx).holds(Instant::now(), cx.reduce_motion()) {
        stage.clone().cached(StyleRefinement::default().size_full()).into_any_element()
    } else {
        stage.clone().into_any_element()
    }
}

impl<S: Scene> Render for Stage<S> {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        stage_canvas(cx.entity())
    }
}

/// The canvas that fills and paints `stage`, and asks for its next frame while it moves.
fn stage_canvas<S: Scene>(stage: Entity<Stage<S>>) -> impl IntoElement {
    let (a, b) = (stage.clone(), stage);
    canvas(
        move |bounds, window, cx| {
            let reduce = cx.reduce_motion();
            a.update(cx, |stage, _| {
                let still = reduce || stage.force_still;
                stage.draw(bounds, still, window)
            });
        },
        move |bounds, (), window, cx| {
            let now = Instant::now();
            let (moving, wait) = b.update(cx, |stage, cx| {
                stage.paint(bounds, window, cx);
                (stage.scene.moving() && !stage.force_still && stage.awake(now), stage.frame_wait(now))
            });
            if !moving || cx.reduce_motion() {
                return;
            }
            let Some(wait) = wait else {
                window.request_animation_frame();
                return;
            };
            let handle = window.window_handle();
            let (id, due) = (handle.window_id(), now + wait);
            if claim_frame(id, due) {
                cx.spawn(async move |cx| {
                    cx.background_executor().timer(wait).await;
                    frame_came(id, due);
                    handle.update(cx, |_, window, _| window.refresh()).ok();
                })
                .detach();
            }
        },
    )
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::Measure;

    struct Spinning(bool);

    impl Scene for Spinning {
        fn draw(&mut self, _: Frame, _: &mut dyn Measure, _: &mut DrawList) {}

        fn busy(&self) -> bool {
            self.0
        }
    }

    fn stage(busy: bool) -> Stage<Spinning> {
        Stage::new(Spinning(busy), Vec::new(), gpui::black(), 6.0).at_most(30)
    }

    #[test]
    fn a_scene_stops_asking_for_frames_once_it_has_settled() {
        let mut s = stage(false);
        let now = Instant::now();
        assert!(s.awake(now), "a scene not yet drawn moves");
        s.wake();
        assert!(s.awake(now + SETTLE / 2));
        assert!(!s.awake(now + SETTLE + Duration::from_secs(1)), "an idle screen costs nothing");
    }

    #[test]
    fn a_busy_scene_that_has_settled_draws_fewer_frames() {
        let mut s = stage(true);
        let now = Instant::now();
        s.wake();
        assert_eq!(s.frame_wait(now), Some(Duration::from_secs_f32(1.0 / 30.0)), "just woken: its own rate");
        let later = now + SETTLE + Duration::from_millis(1);
        assert_eq!(s.frame_wait(later), Some(Duration::from_secs_f32(1.0 / BUSY_FPS as f32)), "busy only: the busy rate");
    }

    #[test]
    fn a_settled_frame_holds_until_something_changes() {
        let mut s = stage(false);
        let now = Instant::now();
        assert!(!s.holds(now, false), "nothing drawn yet");
        s.drawn = Some((Bounds::default(), false));
        s.dirty = false;
        assert!(!s.holds(now, false), "still in its intro");
        s.awake_until = Some(now);
        let later = now + Duration::from_millis(1);
        assert!(s.holds(later, false), "settled: the last paint is reused");
        assert!(!s.holds(later, true), "drawn moving, now reduced: the still frame is drawn");
        s.wake();
        assert!(!s.holds(Instant::now(), false), "woken: drawn again");
        let mut busy = stage(true);
        busy.drawn = Some((Bounds::default(), false));
        busy.dirty = false;
        busy.awake_until = Some(now);
        assert!(!busy.holds(later, false), "a live turn keeps its scene moving");
    }

    #[test]
    fn stages_in_one_window_share_one_frame_timer() {
        let window = gpui::WindowId::from(7u64);
        let now = Instant::now();
        let soon = now + Duration::from_millis(33);
        assert!(claim_frame(window, soon), "the first stage starts the timer");
        assert!(!claim_frame(window, soon + Duration::from_millis(30)), "a later frame rides on it");
        assert!(claim_frame(window, now + Duration::from_millis(10)), "an earlier one gets its own");
        frame_came(window, now + Duration::from_millis(10));
        assert!(claim_frame(window, soon), "once it came, the next can be claimed");
    }

    #[test]
    fn a_busy_scene_keeps_moving_and_a_woken_one_moves_again() {
        let mut busy = stage(true);
        busy.wake();
        assert!(busy.awake(Instant::now() + SETTLE * 10), "a live turn keeps its scene moving");
        let mut s = stage(false);
        s.awake_until = Some(Instant::now());
        assert!(!s.awake(Instant::now() + Duration::from_millis(1)));
        s.wake();
        assert!(s.awake(Instant::now()), "a change or a drag wakes it");
        assert!(s.dirty, "and the held frame is drawn again");
    }
}
