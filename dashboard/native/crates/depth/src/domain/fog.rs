//! Depth fog: far dots fade toward the ground, never below a floor.

/// `fade(z) = clamp(near - z / span, floor, 1)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fog {
    /// The opacity the line would have at depth 0 (above 1 keeps the near field at full).
    pub near: f32,
    /// Depth over which the opacity falls by 1.
    pub span: f32,
    /// The lowest opacity fog leaves.
    pub floor: f32,
}

impl Fog {
    /// No fog.
    pub const CLEAR: Self = Self { near: 1.0, span: f32::INFINITY, floor: 1.0 };

    /// The opacity at depth `z`.
    #[inline]
    pub fn fade(&self, z: f32) -> f32 {
        (self.near - z / self.span).clamp(self.floor, 1.0)
    }
}

/// A fade down the screen: `clamp(top - y * per_px, 0, 1)` (the Usage field fades out before
/// the meters).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenFade {
    /// The opacity the line would have at y = 0.
    pub top: f32,
    /// How much opacity each pixel down takes away.
    pub per_px: f32,
}

impl ScreenFade {
    /// The opacity at screen height `y`.
    #[inline]
    pub fn at(&self, y: f32) -> f32 {
        (self.top - y * self.per_px).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fades_with_depth_down_to_the_floor() {
        let fog = Fog { near: 1.5, span: 34.0, floor: 0.25 };
        assert_eq!(fog.fade(5.0), 1.0);
        assert!((fog.fade(34.0) - 0.5).abs() < 1e-6);
        assert_eq!(fog.fade(500.0), 0.25);
        assert_eq!(Fog::CLEAR.fade(1e6), 1.0);
    }

    #[test]
    fn screen_fade() {
        let fade = ScreenFade { top: 1.25, per_px: 1.35 / 288.0 };
        assert_eq!(fade.at(0.0), 1.0);
        assert_eq!(fade.at(288.0), 0.0);
    }
}
