//! The perspective camera: an eye, an orthonormal basis and a focal length in pixels.

use super::vec3::Vec3;

/// Points closer to the eye than this (along the view direction) are not drawn.
pub const NEAR: f32 = 0.5;

/// A pinhole camera. `project` maps a scene point to the screen: x grows right, y grows down,
/// both in pixels from the drawing's top-left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// Where the eye is.
    pub eye: Vec3,
    /// The view direction (unit).
    pub forward: Vec3,
    /// Screen right (unit).
    pub right: Vec3,
    /// Screen up (unit).
    pub up: Vec3,
    /// Pixels per unit at depth 1.
    pub focal: f32,
    /// Where the view direction meets the screen, in pixels.
    pub center: (f32, f32),
}

/// A projected point: screen position and depth along the view direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projected {
    /// Pixels from the left.
    pub x: f32,
    /// Pixels from the top.
    pub y: f32,
    /// Depth (scene units along the view direction).
    pub z: f32,
}

impl Camera {
    /// A camera at `eye` looking at `target`, y up (the mocks' `camera()`).
    pub fn look_at(eye: Vec3, target: Vec3, focal: f32, center: (f32, f32)) -> Self {
        let forward = (target - eye).normalized();
        let right = forward.cross(Vec3::Y).normalized();
        let up = right.cross(forward);
        Self { eye, forward, right, up, focal, center }
    }

    /// A camera at the origin looking along +z with screen y following +y (downward): the
    /// plain `x * focal / z` projection of a field that flies toward the viewer.
    pub fn pinhole(focal: f32, center: (f32, f32)) -> Self {
        Self {
            eye: Vec3::ZERO,
            forward: Vec3::new(0.0, 0.0, 1.0),
            right: Vec3::new(1.0, 0.0, 0.0),
            up: Vec3::new(0.0, -1.0, 0.0),
            focal,
            center,
        }
    }

    /// Where `p` lands on the screen, or `None` behind the near plane.
    #[inline]
    pub fn project(&self, p: Vec3) -> Option<Projected> {
        let d = p - self.eye;
        let z = d.dot(self.forward);
        if z < NEAR {
            return None;
        }
        let k = self.focal / z;
        Some(Projected { x: self.center.0 + d.dot(self.right) * k, y: self.center.1 - d.dot(self.up) * k, z })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_target_lands_in_the_centre() {
        let cam = Camera::look_at(Vec3::new(3.0, 4.0, 10.0), Vec3::new(0.0, 1.0, 0.0), 800.0, (640.0, 400.0));
        let q = cam.project(Vec3::new(0.0, 1.0, 0.0)).expect("in front");
        assert!((q.x - 640.0).abs() < 1e-3 && (q.y - 400.0).abs() < 1e-3);
    }

    #[test]
    fn right_is_right_and_up_is_up() {
        let cam = Camera::look_at(Vec3::new(0.0, 0.0, 10.0), Vec3::ZERO, 100.0, (0.0, 0.0));
        let q = cam.project(Vec3::new(1.0, 1.0, 0.0)).expect("in front");
        assert!((q.x - 10.0).abs() < 1e-4 && (q.y + 10.0).abs() < 1e-4 && (q.z - 10.0).abs() < 1e-5);
    }

    #[test]
    fn behind_the_eye_is_not_drawn() {
        let cam = Camera::look_at(Vec3::new(0.0, 0.0, 10.0), Vec3::ZERO, 100.0, (0.0, 0.0));
        assert_eq!(cam.project(Vec3::new(0.0, 0.0, 11.0)), None);
        assert_eq!(cam.project(Vec3::new(0.0, 0.0, 9.6)), None);
    }

    #[test]
    fn pinhole_keeps_y_down() {
        let cam = Camera::pinhole(520.0, (640.0, 176.0));
        let q = cam.project(Vec3::new(2.0, 1.0, 4.0)).expect("in front");
        assert_eq!((q.x, q.y, q.z), (640.0 + 260.0, 176.0 + 130.0, 4.0));
    }
}
