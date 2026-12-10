//! A 3D vector of `f32`: the value every position, direction and offset uses.

use std::ops::{Add, Mul, Sub};

/// A point or direction in the scene's space (y up).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    /// Right.
    pub x: f32,
    /// Up.
    pub y: f32,
    /// Toward the viewer at yaw 0.
    pub z: f32,
}

impl Vec3 {
    /// The origin.
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0);
    /// Up.
    pub const Y: Self = Self::new(0.0, 1.0, 0.0);

    /// A vector from its parts.
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    /// The dot product.
    #[inline]
    pub fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    /// The cross product.
    #[inline]
    pub fn cross(self, o: Self) -> Self {
        Self::new(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }

    /// The length.
    #[inline]
    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    /// The same direction at length 1 (the zero vector stays zero).
    #[inline]
    pub fn normalized(self) -> Self {
        let l = self.length();
        if l > 0.0 {
            self * (1.0 / l)
        } else {
            self
        }
    }

    /// Turned about the y axis by an angle given as its cosine and sine (the mocks' turn:
    /// `x' = x cos - z sin`, `z' = x sin + z cos`).
    #[inline]
    pub fn turned_y(self, cos: f32, sin: f32) -> Self {
        Self::new(self.x * cos - self.z * sin, self.y, self.x * sin + self.z * cos)
    }

    /// The point a fraction `u` of the way to `o`.
    #[inline]
    pub fn lerp(self, o: Self, u: f32) -> Self {
        self + (o - self) * u
    }
}

impl Add for Vec3 {
    type Output = Self;
    #[inline]
    fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl Sub for Vec3 {
    type Output = Self;
    #[inline]
    fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

impl Mul<f32> for Vec3 {
    type Output = Self;
    #[inline]
    fn mul(self, k: f32) -> Self {
        Self::new(self.x * k, self.y * k, self.z * k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basics() {
        let x = Vec3::new(1.0, 0.0, 0.0);
        assert_eq!(x.cross(Vec3::Y), Vec3::new(0.0, 0.0, 1.0));
        assert_eq!(Vec3::new(3.0, 4.0, 0.0).length(), 5.0);
        assert_eq!(Vec3::ZERO.normalized(), Vec3::ZERO);
        assert_eq!(x.lerp(Vec3::ZERO, 0.25), Vec3::new(0.75, 0.0, 0.0));
    }

    #[test]
    fn a_quarter_turn() {
        let (s, c) = std::f32::consts::FRAC_PI_2.sin_cos();
        let v = Vec3::new(1.0, 2.0, 0.0).turned_y(c, s);
        assert!((v.x).abs() < 1e-6 && (v.z - 1.0).abs() < 1e-6 && v.y == 2.0);
    }
}
