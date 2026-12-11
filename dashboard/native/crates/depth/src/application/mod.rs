//! The ports a scene and its labels use, and the threads a big field is projected on.

pub mod parallel;

use crate::domain::draw::{DrawList, Face};

/// The most frames a second an ambient scene draws (the Usage backdrop, Chat's routing scenes):
/// they turn a few degrees a second, so 30 look the same as 120 and cost a quarter of the work.
pub const AMBIENT_FPS: u32 = 30;

/// What a scene is told each frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// The drawing's width, in pixels.
    pub width: f32,
    /// The drawing's height, in pixels.
    pub height: f32,
    /// Seconds since the scene was first shown (fixed for a still frame).
    pub t: f32,
    /// Seconds since the last frame (0 for a still frame).
    pub dt: f32,
    /// True when motion is reduced: draw one settled frame.
    pub still: bool,
}

/// Measures text, so a scene can centre and fit its labels.
pub trait Measure {
    /// The width of `text` in `face` at `size` pixels.
    fn width(&mut self, text: &str, face: Face, size: f32) -> f32;
}

/// A 3D scene: fills a draw list for a frame.
pub trait Scene: 'static {
    /// Fills `out` (already cleared) for `frame`.
    fn draw(&mut self, frame: Frame, measure: &mut dyn Measure, out: &mut DrawList);

    /// Whether the scene wants another frame after this one.
    fn moving(&self) -> bool {
        true
    }

    /// Whether the scene keeps moving past its settle time (it shows work under way).
    fn busy(&self) -> bool {
        false
    }
}
