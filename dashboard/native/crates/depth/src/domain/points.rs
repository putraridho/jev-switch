//! World-space dots and the lens that turns them into screen dots: perspective size, fog,
//! culling and the choice of mark, in one plain `f32` pass over structs of arrays.

use super::camera::{Camera, Projected, NEAR};
use super::draw::{DrawList, Mark};
use super::fog::{Fog, ScreenFade};
use super::vec3::Vec3;

/// Dots in the scene's space. Static fields (dust, filaments) are built once and only
/// projected each frame.
#[derive(Clone, Debug, Default)]
pub struct Points {
    /// Positions, x.
    pub x: Vec<f32>,
    /// Positions, y.
    pub y: Vec<f32>,
    /// Positions, z.
    pub z: Vec<f32>,
    /// Size at depth 1, before the lens's scale.
    pub size: Vec<f32>,
    /// Opacity before fog.
    pub alpha: Vec<f32>,
    /// Palette entries.
    pub ink: Vec<u8>,
    /// Hollow dots become rings once big enough (see [`RingRule`]).
    pub hollow: Vec<bool>,
}

impl Points {
    /// Empty, with room for `n` dots.
    pub fn with_capacity(n: usize) -> Self {
        Self {
            x: Vec::with_capacity(n),
            y: Vec::with_capacity(n),
            z: Vec::with_capacity(n),
            size: Vec::with_capacity(n),
            alpha: Vec::with_capacity(n),
            ink: Vec::with_capacity(n),
            hollow: Vec::with_capacity(n),
        }
    }

    /// Adds a dot.
    pub fn push(&mut self, p: Vec3, size: f32, alpha: f32, ink: u8, hollow: bool) {
        self.x.push(p.x);
        self.y.push(p.y);
        self.z.push(p.z);
        self.size.push(size);
        self.alpha.push(alpha);
        self.ink.push(ink);
        self.hollow.push(hollow);
    }

    /// How many dots.
    pub fn len(&self) -> usize {
        self.x.len()
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.x.is_empty()
    }

    /// Dot `i`'s position.
    pub fn at(&self, i: usize) -> Vec3 {
        Vec3::new(self.x[i], self.y[i], self.z[i])
    }
}

/// When a hollow dot is drawn as a ring, and how thick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RingRule {
    /// Hollow dots at least this big (pixels) are rings; smaller ones are filled.
    pub from: f32,
    /// The thinnest line.
    pub min_width: f32,
    /// The line as a share of the diameter.
    pub share: f32,
}

/// How world dots become screen dots.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    /// The camera.
    pub camera: Camera,
    /// Depth fog.
    pub fog: Fog,
    /// A dot of size 1 at depth 1 is this many pixels across (it shrinks as 1 / depth).
    pub scale: f32,
    /// Dots fainter than this are skipped.
    pub cull: f32,
    /// Dots at least this big (pixels) are discs; smaller ones are squares.
    pub disc_from: f32,
    /// Rings for hollow dots, if any.
    pub ring: Option<RingRule>,
    /// A fade down the screen, if any.
    pub screen: Option<ScreenFade>,
    /// Dots whose centre is outside this horizontal span are skipped, if set.
    pub clip_x: Option<(f32, f32)>,
    /// Dots whose centre is outside this vertical span are skipped, if set.
    pub clip_y: Option<(f32, f32)>,
}

impl Lens {
    /// A lens with the mocks' defaults: cull below 1% opacity, discs from 1.1 px, no rings,
    /// no screen fade, no clipping.
    pub fn new(camera: Camera, fog: Fog, scale: f32) -> Self {
        Self { camera, fog, scale, cull: 0.01, disc_from: 1.1, ring: None, screen: None, clip_x: None, clip_y: None }
    }

    /// Projects every dot of `pts` into `out`, in order.
    pub fn render(&self, pts: &Points, out: &mut DrawList) {
        self.render_range(pts, 0..pts.len(), out);
    }

    /// Projects the dots `range` of `pts` into `out`, in order: a part of [`Lens::render`],
    /// so parts can be projected side by side and joined.
    pub fn render_range(&self, pts: &Points, range: std::ops::Range<usize>, out: &mut DrawList) {
        let c = &self.camera;
        let (ex, ey, ez) = (c.eye.x, c.eye.y, c.eye.z);
        let (f, r, u) = (c.forward, c.right, c.up);
        for i in range {
            let (dx, dy, dz) = (pts.x[i] - ex, pts.y[i] - ey, pts.z[i] - ez);
            let z = dx * f.x + dy * f.y + dz * f.z;
            if z < NEAR {
                continue;
            }
            let k = c.focal / z;
            let x = c.center.0 + (dx * r.x + dy * r.y + dz * r.z) * k;
            let y = c.center.1 - (dx * u.x + dy * u.y + dz * u.z) * k;
            self.put(Projected { x, y, z }, pts.size[i], pts.alpha[i], pts.ink[i], pts.hollow[i], out);
        }
    }

    /// Projects one dot into `out`.
    #[inline]
    pub fn dot(&self, p: Vec3, size: f32, alpha: f32, ink: u8, out: &mut DrawList) {
        if let Some(q) = self.camera.project(p) {
            self.put(q, size, alpha, ink, false, out);
        }
    }

    /// Adds a dot already projected (when the scene needs its screen position first): fog,
    /// screen fade, culling, perspective size and the choice of mark.
    #[inline]
    pub fn put(&self, q: Projected, size: f32, alpha: f32, ink: u8, hollow: bool, out: &mut DrawList) {
        let Projected { x, y, z } = q;
        if let Some((lo, hi)) = self.clip_x {
            if x < lo || x > hi {
                return;
            }
        }
        if let Some((lo, hi)) = self.clip_y {
            if y < lo || y > hi {
                return;
            }
        }
        let mut a = alpha * self.fog.fade(z);
        if let Some(screen) = self.screen {
            a *= screen.at(y);
        }
        if a < self.cull {
            return;
        }
        let s = size * self.scale / z;
        // A dot under a pixel is painted a pixel wide at `s * s` of its opacity (the painter's
        // coverage rule): when that is below the cull it would not show, so skip it here.
        if s < 1.0 && a * s * s < self.cull {
            return;
        }
        match self.ring {
            Some(ring) if hollow && s > ring.from => out.dot(x, y, s, a.min(1.0), ink, Mark::Ring, (s * ring.share).max(ring.min_width)),
            _ => out.dot(x, y, s, a.min(1.0), ink, if s < self.disc_from { Mark::Square } else { Mark::Disc }, 0.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lens() -> Lens {
        Lens::new(Camera::look_at(Vec3::new(0.0, 0.0, 10.0), Vec3::ZERO, 100.0, (50.0, 50.0)), Fog::CLEAR, 10.0)
    }

    #[test]
    fn size_shrinks_with_depth_and_marks_follow_size() {
        let mut pts = Points::default();
        pts.push(Vec3::ZERO, 1.0, 0.5, 2, false); // depth 10: 1 px, a square
        pts.push(Vec3::new(0.0, 0.0, 5.0), 1.0, 0.5, 2, false); // depth 5: 2 px, a disc
        let mut out = DrawList::default();
        lens().render(&pts, &mut out);
        assert_eq!(out.size, vec![1.0, 2.0]);
        assert_eq!(out.mark, vec![Mark::Square, Mark::Disc]);
        assert_eq!((out.x[0], out.y[0], out.ink[1]), (50.0, 50.0, 2));
    }

    #[test]
    fn dots_too_small_to_show_are_skipped() {
        let mut pts = Points::default();
        pts.push(Vec3::ZERO, 0.05, 0.5, 0, false); // 0.05 px: 0.5 * 0.0025 of its opacity, gone
        pts.push(Vec3::ZERO, 0.5, 0.5, 0, false); // half a pixel: a quarter of 0.5, kept
        let mut out = DrawList::default();
        lens().render(&pts, &mut out);
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn faint_behind_and_clipped_dots_are_skipped() {
        let mut l = lens();
        l.clip_x = Some((0.0, 100.0));
        let mut pts = Points::default();
        pts.push(Vec3::ZERO, 1.0, 0.005, 0, false);
        pts.push(Vec3::new(0.0, 0.0, 20.0), 1.0, 1.0, 0, false);
        pts.push(Vec3::new(9.0, 0.0, 0.0), 1.0, 1.0, 0, false);
        let mut out = DrawList::default();
        l.render(&pts, &mut out);
        assert_eq!(out.len(), 0);
    }

    #[test]
    fn hollow_dots_ring_when_big() {
        let mut l = lens();
        l.ring = Some(RingRule { from: 2.2, min_width: 0.7, share: 0.15 });
        let mut pts = Points::default();
        pts.push(Vec3::new(0.0, 0.0, 5.0), 3.0, 1.0, 0, true); // 6 px: a ring
        pts.push(Vec3::ZERO, 1.0, 1.0, 0, true); // 1 px: a square
        let mut out = DrawList::default();
        l.render(&pts, &mut out);
        assert_eq!(out.mark, vec![Mark::Ring, Mark::Square]);
        assert!((out.stroke[0] - 0.9).abs() < 1e-6);
    }

    #[test]
    fn single_dots_match_the_batch() {
        let l = lens();
        let mut pts = Points::default();
        let p = Vec3::new(1.0, -2.0, 3.0);
        pts.push(p, 1.5, 0.7, 1, false);
        let (mut a, mut b) = (DrawList::default(), DrawList::default());
        l.render(&pts, &mut a);
        l.dot(p, 1.5, 0.7, 1, &mut b);
        assert_eq!((a.x, a.y, a.size, a.alpha), (b.x, b.y, b.size, b.alpha));
    }
}
