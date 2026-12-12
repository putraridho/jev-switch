//! Motion ("Motion · Flashboard"): what arrives moves on a damped spring and carries a little
//! past the mark; what leaves is quick and plain (100 ms, ease-in); colour changes keep
//! `--ease`. Every overlay animates with these tokens, so a timing is changed here once.
//!
//! The curves are plain arithmetic (tested without a window). GPUI's
//! [`with_animation`](gpui::AnimationExt::with_animation) already draws the end state, with no
//! frames scheduled, when [`App::reduce_motion`] is set; [`init`] sets it from the system's
//! preference, so reduced motion shows one still frame everywhere.
//!
//! GPUI divs carry no transform, so a "scale 0.96 → 1" is drawn as the same fade with a short
//! rise; positions move through offsets ([`Enter::offset`]).

use std::time::{Duration, Instant};

use gpui::{Animation, App};

/// Hover tints, menus and popovers: 120 ms.
pub const FAST: Duration = Duration::from_millis(120);
/// Fades, the scrim, a moving selection: 200 ms.
pub const BASE: Duration = Duration::from_millis(200);
/// The slow token: 400 ms.
pub const SLOW: Duration = Duration::from_millis(400);
/// Everything that leaves: 100 ms on [`EASE_IN`].
pub const EXIT: Duration = Duration::from_millis(100);
/// How long a tooltip waits before it shows.
pub const TOOLTIP: Duration = Duration::from_millis(300);
/// Between two rows that land one after another.
pub const STAGGER: Duration = Duration::from_millis(20);
/// One step of the checking dots' pulse.
pub const PULSE_STEP: Duration = Duration::from_millis(110);
/// One loop of the working dots: 1100 ms (ten pulse steps).
pub const PULSE: Duration = Duration::from_millis(1100);

/// A CSS `cubic-bezier(x1, y1, x2, y2)` from (0, 0) to (1, 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubicBezier {
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
}

/// `--ease`, `cubic-bezier(.2, 0, 0, 1)`: colour, fades, menus.
pub const EASE: CubicBezier = CubicBezier::new(0.2, 0.0, 0.0, 1.0);
/// `--ease-in`, `cubic-bezier(.4, 0, 1, 1)`: everything that leaves.
pub const EASE_IN: CubicBezier = CubicBezier::new(0.4, 0.0, 1.0, 1.0);

impl CubicBezier {
    /// The curve through the control points (x1, y1) and (x2, y2).
    pub const fn new(x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
        Self { x1, y1, x2, y2 }
    }

    /// The eased value at `t` (0..=1, clamped): solves x(s) = t, returns y(s).
    pub fn at(&self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        let s = self.solve_x(t);
        bezier(s, self.y1, self.y2)
    }

    /// The curve parameter whose x is `x`: a few Newton steps, then bisection if they stall.
    fn solve_x(&self, x: f32) -> f32 {
        let mut s = x;
        for _ in 0..8 {
            let error = bezier(s, self.x1, self.x2) - x;
            if error.abs() < 1e-5 {
                return s;
            }
            let slope = bezier_slope(s, self.x1, self.x2);
            if slope.abs() < 1e-6 {
                break;
            }
            s -= error / slope;
        }
        let (mut low, mut high) = (0.0_f32, 1.0_f32);
        s = x;
        for _ in 0..32 {
            let value = bezier(s, self.x1, self.x2);
            if (value - x).abs() < 1e-5 {
                break;
            }
            if value < x {
                low = s;
            } else {
                high = s;
            }
            s = (low + high) / 2.0;
        }
        s
    }
}

/// One coordinate of a cubic Bézier from 0 to 1 with inner control values `a` and `b`.
fn bezier(s: f32, a: f32, b: f32) -> f32 {
    let r = 1.0 - s;
    3.0 * r * r * s * a + 3.0 * r * s * s * b + s * s * s
}

/// The derivative of [`bezier`] in `s`.
fn bezier_slope(s: f32, a: f32, b: f32) -> f32 {
    let r = 1.0 - s;
    3.0 * r * r * a + 6.0 * r * s * (b - a) + 3.0 * s * s * (1.0 - b)
}

/// `--ease` at `t`.
pub fn ease(t: f32) -> f32 {
    EASE.at(t)
}

/// `--ease-in` at `t`.
pub fn ease_in(t: f32) -> f32 {
    EASE_IN.at(t)
}

/// A damped spring (mass 1) from 0 to 1 that starts at rest, run for `duration`: by then it
/// has settled, and the last frame snaps to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    /// k: how hard it pulls toward the mark.
    pub stiffness: f32,
    /// c: how quickly it calms.
    pub damping: f32,
    /// How long it runs.
    pub duration: Duration,
}

/// `spring-heavy`, 367 ms, k 900 c 46: drawers to the side, sheets, the approval panel.
pub const SPRING_HEAVY: Spring = Spring::new(900.0, 46.0, 367);
/// `spring-firm`, 325 ms, k 1000 c 44: dialogs, drawers, rows, toasts.
pub const SPRING_FIRM: Spring = Spring::new(1000.0, 44.0, 325);
/// `spring-key`, 350 ms, k 1400 c 44: a pressed button coming back.
pub const SPRING_KEY: Spring = Spring::new(1400.0, 44.0, 350);
/// `spring-pop`, 462 ms, k 1100 c 32: result marks, a hovered dot.
pub const SPRING_POP: Spring = Spring::new(1100.0, 32.0, 462);

impl Spring {
    /// A spring with stiffness `k`, damping `c`, run for `ms` milliseconds.
    pub const fn new(k: f32, c: f32, ms: u64) -> Self {
        Self { stiffness: k, damping: c, duration: Duration::from_millis(ms) }
    }

    /// The position at `progress` (0..=1 of the duration). May pass 1 on the way (that's the
    /// carry past the mark); exactly 1 at the end.
    pub fn at(&self, progress: f32) -> f32 {
        if progress <= 0.0 {
            return 0.0;
        }
        if progress >= 1.0 {
            return 1.0;
        }
        let time = progress * self.duration.as_secs_f32();
        let natural = self.stiffness.sqrt();
        let zeta = self.damping / (2.0 * natural);
        if zeta < 1.0 {
            let damped = natural * (1.0 - zeta * zeta).sqrt();
            let decay = (-zeta * natural * time).exp();
            1.0 - decay * ((damped * time).cos() + zeta * natural / damped * (damped * time).sin())
        } else {
            // Critically damped (or over): no carry.
            1.0 - (1.0 + natural * time) * (-natural * time).exp()
        }
    }

    /// The GPUI animation that runs this spring once.
    pub fn animation(self) -> Animation {
        Animation::new(self.duration).with_easing(move |t| self.at(t))
    }
}

/// An animation of `duration` on `--ease`.
pub fn eased(duration: Duration) -> Animation {
    Animation::new(duration).with_easing(ease)
}

/// The exit animation: 100 ms on `--ease-in`.
pub fn exit() -> Animation {
    Animation::new(EXIT).with_easing(ease_in)
}

/// How a surface arrives (the spec's "Enter" column). The animator gets linear time over
/// [`Enter::duration`] and asks [`Enter::opacity`] and [`Enter::offset`] for that moment,
/// so one animation carries a fade on one curve and a move on another.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Enter {
    /// Dialog: fade over `base` on `--ease`, settle on `spring-firm`.
    Dialog,
    /// Menu or popover: fade + 4 px toward its anchor, `fast` on `--ease`. `from_above` when
    /// it opens below its trigger (so it moves down into place).
    Menu {
        /// It moves down into place (it sits under its trigger).
        from_above: bool,
    },
    /// A sheet rising from the bottom on `spring-heavy`; the scrim fades over `base`.
    Sheet,
    /// A toast: rise 8 px + fade on `spring-firm`.
    Toast,
    /// The scrim behind a dialog, a drawer or a sheet: fade over `base` on `--ease`.
    Scrim,
    /// A turn, a step, a status line or a queued row landing in a list: rise 6 px + fade on
    /// `spring-firm`, one row [`STAGGER`] after the one before.
    Row,
    /// The approval panel unrolling up out of the composer: rise 10 px + fade on `spring-heavy`.
    Panel,
    /// A drawer sliding in from the window's side on `spring-firm`; `from_right` for one on
    /// the right. Its travel is its width.
    Drawer {
        /// It sits on the right edge (else the left).
        from_right: bool,
    },
}

impl Enter {
    /// How long the whole entrance lasts.
    pub fn duration(self) -> Duration {
        match self {
            Self::Dialog | Self::Toast | Self::Row | Self::Drawer { .. } => SPRING_FIRM.duration,
            Self::Menu { .. } => FAST,
            Self::Sheet | Self::Panel => SPRING_HEAVY.duration,
            Self::Scrim => BASE,
        }
    }

    /// The animation to hand to `with_animation`: linear time; [`Self::opacity`] and
    /// [`Self::offset`] put the curves on it.
    pub fn animation(self) -> Animation {
        Animation::new(self.duration())
    }

    /// The opacity at `progress` (linear time, 0..=1).
    pub fn opacity(self, progress: f32) -> f32 {
        let total = self.duration().as_secs_f32();
        let over = |fade: Duration| ease((progress * total / fade.as_secs_f32()).min(1.0));
        match self {
            Self::Dialog | Self::Sheet | Self::Scrim | Self::Toast | Self::Row | Self::Panel => over(BASE),
            // A drawer is opaque from the start: it slides, it does not fade.
            Self::Drawer { .. } => 1.0,
            Self::Menu { .. } => over(FAST),
        }
    }

    /// How far (px, down positive) the surface still is from its place at `progress`.
    /// `travel` is the sheet's full distance (its height, or more); the others ignore it.
    pub fn offset(self, progress: f32, travel: f32) -> f32 {
        match self {
            Self::Dialog => 6.0 * (1.0 - SPRING_FIRM.at(progress)),
            Self::Menu { from_above } => {
                let left = 4.0 * (1.0 - ease(progress));
                if from_above {
                    -left
                } else {
                    left
                }
            }
            // A sheet sits on the window's edge: it may not carry past it.
            Self::Sheet => travel * (1.0 - SPRING_HEAVY.at(progress).min(1.0)),
            Self::Toast => 8.0 * (1.0 - SPRING_FIRM.at(progress)),
            Self::Row => 6.0 * (1.0 - SPRING_FIRM.at(progress)),
            Self::Panel => 10.0 * (1.0 - SPRING_HEAVY.at(progress)),
            // Like a sheet, a drawer sits on the window's edge and may not carry past it.
            Self::Drawer { .. } => travel * (1.0 - SPRING_FIRM.at(progress).min(1.0)),
            Self::Scrim => 0.0,
        }
    }

    /// `element` drawn `progress` (linear time, 0..=1) into this entrance, `travel` px for a
    /// drawer or a sheet; as it is once settled when `progress` is `None` or 1.
    pub fn part_way<E: gpui::Styled>(self, element: E, progress: Option<f32>, travel: f32) -> E {
        let Some(p) = progress.filter(|p| *p < 1.0) else { return element };
        let shift = crate::px(self.offset(p, travel));
        let element = element.opacity(self.opacity(p)).relative();
        match self {
            Self::Drawer { from_right: true } => element.left(shift),
            Self::Drawer { from_right: false } => element.left(-shift),
            _ => element.top(shift),
        }
    }

    /// How far (0..1, linear time) into this entrance something that began at `since` is at
    /// `now`: 0 while it waits for its turn, `None` once it has settled.
    pub fn progress(self, since: Instant, now: Instant) -> Option<f32> {
        let p = now.saturating_duration_since(since).as_secs_f32() / self.duration().as_secs_f32();
        (p < 1.0).then_some(p)
    }
}

/// A surface that leaves the way the spec says (fade out over [`EXIT`] on `--ease-in`) though
/// its owner simply stops drawing it: told each frame what is open, it hands back what to draw,
/// the open one or, for [`EXIT`] after it closed, the one leaving with how far it has gone.
#[derive(Clone, Copy, Debug)]
pub struct Leave<T> {
    shown: Option<T>,
    leaving: Option<(T, Instant)>,
}

impl<T> Default for Leave<T> {
    fn default() -> Self {
        Self { shown: None, leaving: None }
    }
}

impl<T: Clone + PartialEq> Leave<T> {
    /// What to draw `now` when `open` is open: the open surface (no progress), else the one
    /// that just closed and how far (0..1) it is through leaving; nothing once it has gone, or
    /// at once when motion is reduced (`still`).
    pub fn frame(&mut self, open: Option<T>, now: Instant, still: bool) -> Option<(T, Option<f32>)> {
        if let Some(open) = open {
            self.shown = Some(open.clone());
            self.leaving = None;
            return Some((open, None));
        }
        if let Some(was) = self.shown.take() {
            self.leaving = (!still).then_some((was, now));
        }
        let (was, since) = self.leaving.clone()?;
        let p = now.saturating_duration_since(since).as_secs_f32() / EXIT.as_secs_f32();
        if p >= 1.0 {
            self.leaving = None;
            return None;
        }
        Some((was, Some(p)))
    }
}

/// How opaque a leaving surface is, `progress` (0..1) through its exit.
pub fn exit_opacity(progress: f32) -> f32 {
    1.0 - ease_in(progress)
}

/// Dot `i` of a row resting as `rest` (dimmer to the right), `progress` (0..1) into a loop
/// that runs the dimming through the row: at 0 (and under reduced motion) the row is at rest.
pub fn wave(rest: &[f32], i: usize, progress: f32) -> f32 {
    let n = rest.len();
    if n == 0 {
        return 1.0;
    }
    let at = (i as f32 / n as f32 - progress).rem_euclid(1.0) * n as f32;
    let (low, frac) = (at.floor() as usize % n, at.fract());
    rest[low] + (rest[(low + 1) % n] - rest[low]) * frac
}

/// The working dots' loop: [`PULSE`], repeating.
pub fn pulse() -> Animation {
    Animation::new(PULSE).repeat()
}

/// Anything that arrives with an [`Enter`]: one element carries the fade and the move, so
/// every menu, popover and card enters the same way. With reduced motion GPUI draws the end
/// state at once.
pub trait Arrive: gpui::Styled + gpui::IntoElement + 'static {
    /// `self` arriving as `enter` says; `id` keys the animation, so it plays again each time
    /// the element appears.
    fn arrive(self, id: impl Into<gpui::ElementId>, enter: Enter) -> gpui::AnimationElement<Self> {
        self.arrive_over(id, enter, 0.0)
    }

    /// [`Self::arrive`] for a drawer or a sheet that travels `travel` px into place.
    fn arrive_over(self, id: impl Into<gpui::ElementId>, enter: Enter, travel: f32) -> gpui::AnimationElement<Self> {
        use gpui::AnimationExt as _;
        self.with_animation(id, enter.animation(), move |element, p| enter.part_way(element, Some(p), travel))
    }
}

impl<E: gpui::Styled + gpui::IntoElement + 'static> Arrive for E {}

/// Reads the system's wish for less motion and hands it to GPUI ([`App::set_reduce_motion`]),
/// which every `with_animation` respects. `JEV_REDUCED_MOTION=1|0` decides when set;
/// otherwise the desktop's setting is read off the UI thread (GNOME's `enable-animations`,
/// macOS's `reduceMotion`).
pub fn init(cx: &mut App) {
    if let Some(reduce) = parse_flag(std::env::var("JEV_REDUCED_MOTION").ok().as_deref()) {
        cx.set_reduce_motion(reduce);
        return;
    }
    let read = cx.background_executor().spawn(async { system_prefers_reduced_motion() });
    cx.spawn(async move |cx| {
        let reduce = read.await;
        if reduce {
            cx.update(|cx| cx.set_reduce_motion(true));
        }
    })
    .detach();
}

/// `1`, `true`, `yes`, `on` → true; `0`, `false`, `no`, `off` → false; else none.
pub fn parse_flag(value: Option<&str>) -> Option<bool> {
    match value?.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" | "reduce" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

/// Whether the desktop asks for less motion; false when it can't be read.
fn system_prefers_reduced_motion() -> bool {
    let read = |program: &str, args: &[&str]| -> Option<String> {
        let out = std::process::Command::new(program).args(args).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
    };
    if cfg!(target_os = "macos") {
        read("defaults", &["read", "com.apple.universalaccess", "reduceMotion"]).is_some_and(|v| v == "1")
    } else if cfg!(target_os = "linux") {
        read("gsettings", &["get", "org.gnome.desktop.interface", "enable-animations"]).is_some_and(|v| v == "false")
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_curves_start_at_0_and_end_at_1() {
        for curve in [EASE, EASE_IN] {
            assert!(curve.at(0.0).abs() < 1e-4);
            assert!((curve.at(1.0) - 1.0).abs() < 1e-4);
        }
        for spring in [SPRING_HEAVY, SPRING_FIRM, SPRING_KEY, SPRING_POP] {
            assert_eq!(spring.at(0.0), 0.0);
            assert_eq!(spring.at(1.0), 1.0);
        }
    }

    #[test]
    fn ease_is_quick_out_and_ease_in_slow_out() {
        // --ease covers most of the way early; --ease-in starts slowly.
        assert!(ease(0.25) > 0.6, "{}", ease(0.25));
        assert!(ease_in(0.25) < 0.15, "{}", ease_in(0.25));
        // Monotonic.
        let mut last = 0.0;
        for i in 1..=100 {
            let v = ease(i as f32 / 100.0);
            assert!(v >= last - 1e-5);
            last = v;
        }
    }

    #[test]
    fn a_known_point_of_ease_in_matches_css() {
        // cubic-bezier(.4,0,1,1) at x = 0.5 is about 0.3248.
        assert!((ease_in(0.5) - 0.3248).abs() < 0.001, "{}", ease_in(0.5));
    }

    #[test]
    fn springs_carry_a_little_past_the_mark_and_settle() {
        for spring in [SPRING_HEAVY, SPRING_FIRM, SPRING_KEY, SPRING_POP] {
            let peak = (1..100).map(|i| spring.at(i as f32 / 100.0)).fold(0.0_f32, f32::max);
            assert!(peak > 1.0 && peak < 1.2, "{spring:?} peaks at {peak}");
            assert!((spring.at(0.99) - 1.0).abs() < 0.01, "{spring:?} has not settled");
        }
        // The heavy spring carries a few per cent.
        let heavy = (1..100).map(|i| SPRING_HEAVY.at(i as f32 / 100.0)).fold(0.0_f32, f32::max);
        assert!(heavy < 1.05, "{heavy}");
    }

    #[test]
    fn entrances_end_in_place_and_opaque() {
        for enter in [Enter::Dialog, Enter::Menu { from_above: true }, Enter::Sheet, Enter::Toast, Enter::Scrim, Enter::Row, Enter::Panel] {
            assert_eq!(enter.opacity(1.0), 1.0, "{enter:?}");
            assert!(enter.offset(1.0, 400.0).abs() < 1e-4, "{enter:?}");
            assert!(enter.opacity(0.0) < 0.01, "{enter:?}");
        }
        assert!((Enter::Sheet.offset(0.0, 400.0) - 400.0).abs() < 1e-3);
        assert!(Enter::Menu { from_above: true }.offset(0.0, 0.0) < 0.0);
        assert!(Enter::Toast.offset(0.0, 0.0) > 0.0);
        // A sheet never rises past its edge.
        assert!((0..=100).all(|i| Enter::Sheet.offset(i as f32 / 100.0, 400.0) >= 0.0));
    }

    #[test]
    fn a_drawer_slides_its_width_without_fading_or_passing_its_edge() {
        let drawer = Enter::Drawer { from_right: true };
        assert!((drawer.offset(0.0, 300.0) - 300.0).abs() < 1e-3);
        assert!((0..=100).all(|i| drawer.offset(i as f32 / 100.0, 300.0) >= 0.0));
        assert_eq!(drawer.opacity(0.0), 1.0);
    }

    #[test]
    fn progress_waits_for_its_turn_and_ends_once_settled() {
        let now = Instant::now();
        let later = now + STAGGER;
        assert_eq!(Enter::Row.progress(later, now), Some(0.0));
        assert!(Enter::Row.progress(now, now + SPRING_FIRM.duration / 2).is_some_and(|p| (p - 0.5).abs() < 0.01));
        assert_eq!(Enter::Row.progress(now, now + SPRING_FIRM.duration), None);
    }

    #[test]
    fn the_wave_rests_at_the_start_and_runs_through_the_row() {
        let rest = [1.0, 1.0, 1.0, 0.45, 0.25];
        for (i, o) in rest.iter().enumerate() {
            assert!((wave(&rest, i, 0.0) - o).abs() < 1e-5);
            assert!((wave(&rest, i, 1.0) - o).abs() < 1e-5);
        }
        // A fifth of the way round, each dot shows what the one before it showed at rest.
        assert!((wave(&rest, 1, 0.2) - rest[0]).abs() < 1e-4);
        assert!((wave(&rest, 0, 0.2) - rest[4]).abs() < 1e-4);
    }

    #[test]
    fn a_closed_surface_fades_out_over_the_exit_then_is_gone() {
        let now = Instant::now();
        let mut leave = Leave::default();
        assert_eq!(leave.frame(Some(1), now, false), Some((1, None)));
        assert_eq!(leave.frame(None, now, false), Some((1, Some(0.0))));
        assert!(leave.frame(None, now + EXIT / 2, false).is_some_and(|(_, p)| p.is_some_and(|p| (p - 0.5).abs() < 0.01)));
        assert_eq!(leave.frame(None, now + EXIT, false), None);
        assert_eq!(leave.frame(None, now + EXIT * 2, false), None);
        // Opening again stops the exit; under reduced motion it goes at once.
        assert_eq!(leave.frame(Some(2), now, true), Some((2, None)));
        assert_eq!(leave.frame(None, now, true), None);
        assert!(exit_opacity(0.0) > 0.999 && exit_opacity(1.0) < 1e-3);
    }

    #[test]
    fn the_fade_of_a_dialog_ends_before_its_spring() {
        // Base 200 ms of a 325 ms entrance: opaque by 62%.
        assert!(Enter::Dialog.opacity(0.62) > 0.999);
        assert!(Enter::Dialog.opacity(0.3) < 0.999);
    }

    #[test]
    fn the_reduced_motion_flag_reads_common_spellings() {
        assert_eq!(parse_flag(Some("1")), Some(true));
        assert_eq!(parse_flag(Some(" Off ")), Some(false));
        assert_eq!(parse_flag(Some("maybe")), None);
        assert_eq!(parse_flag(None), None);
    }
}
