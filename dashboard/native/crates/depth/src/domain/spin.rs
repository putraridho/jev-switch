//! The constant gentle rotation: a slow turn at rest, about 1.5 times faster while a turn is
//! live, easing between the two over about two seconds.

use std::f32::consts::TAU;

/// The turn rate at rest, radians per second: about one turn in two minutes (the mocks' 0.055).
pub const REST: f32 = 0.055;
/// The turn rate while a turn is live: 1.5 times the rest rate (one turn in about 76 s).
pub const LIVE: f32 = REST * 1.5;
/// How long the change between the two rates takes, in seconds.
pub const EASE: f32 = 2.0;
/// The longest step one frame may take, so a pause (a hidden window) does not jump.
pub const MAX_STEP: f32 = 0.1;

/// The rotation's state: the angle so far and how far it has eased toward the live rate.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spin {
    angle: f32,
    /// 0 at rest, 1 at the live rate.
    blend: f32,
}

impl Spin {
    /// A rotation that starts at `angle`, at rest.
    pub fn at(angle: f32) -> Self {
        Self { angle, blend: 0.0 }
    }

    /// The angle so far, in radians (kept within one turn).
    pub fn angle(&self) -> f32 {
        self.angle
    }

    /// The current rate, radians per second.
    pub fn rate(&self) -> f32 {
        let b = self.blend;
        let eased = b * b * (3.0 - 2.0 * b);
        REST + (LIVE - REST) * eased
    }

    /// Moves time on by `dt` seconds; `live` says whether a turn is running.
    pub fn advance(&mut self, dt: f32, live: bool) {
        let dt = dt.clamp(0.0, MAX_STEP);
        let target = if live { 1.0 } else { 0.0 };
        let before = self.rate();
        let step = dt / EASE;
        self.blend = if self.blend < target { (self.blend + step).min(target) } else { (self.blend - step).max(target) };
        // The mean of the two rates over the step: exact for the linear part of the ease.
        self.angle = (self.angle + (before + self.rate()) * 0.5 * dt).rem_euclid(TAU);
    }

    /// Whether the rate is still changing.
    pub fn easing(&self, live: bool) -> bool {
        self.blend != if live { 1.0 } else { 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(spin: &mut Spin, seconds: f32, live: bool) {
        for _ in 0..(seconds * 60.0).round() as usize {
            spin.advance(1.0 / 60.0, live);
        }
    }

    #[test]
    fn about_two_minutes_a_turn_at_rest() {
        assert!((TAU / REST - 114.2).abs() < 0.1);
        let mut spin = Spin::at(0.0);
        run(&mut spin, 10.0, false);
        assert!((spin.angle() - REST * 10.0).abs() < 1e-3);
    }

    #[test]
    fn live_is_one_and_a_half_times_faster_after_two_seconds() {
        let mut spin = Spin::at(0.0);
        run(&mut spin, 1.0, true);
        assert!(spin.rate() > REST && spin.rate() < LIVE && spin.easing(true));
        run(&mut spin, 1.05, true);
        assert!((spin.rate() - LIVE).abs() < 1e-6 && !spin.easing(true));
        assert!((TAU / LIVE - 76.2).abs() < 0.1);
        run(&mut spin, 2.0, false);
        assert!((spin.rate() - REST).abs() < 1e-6);
    }

    #[test]
    fn a_long_pause_does_not_jump() {
        let mut spin = Spin::at(1.0);
        spin.advance(30.0, false);
        assert!((spin.angle() - (1.0 + REST * MAX_STEP)).abs() < 1e-6);
    }
}
