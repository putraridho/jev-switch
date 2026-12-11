//! Shapes the scenes are built from.

use super::vec3::Vec3;

/// `count` points spread evenly over the unit sphere along a golden spiral, from the top
/// (y = 1) to the bottom (the mocks' globes). One point sits at the top.
pub fn golden_sphere(count: usize) -> Vec<Vec3> {
    let step = std::f64::consts::PI * (3.0 - 5f64.sqrt());
    let last = count.saturating_sub(1).max(1) as f64;
    (0..count)
        .map(|i| {
            let y = 1.0 - (i as f64 / last) * 2.0;
            let r = (1.0 - y * y).max(0.0).sqrt();
            let a = step * i as f64;
            Vec3::new((a.cos() * r) as f32, y as f32, (a.sin() * r) as f32)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_the_unit_sphere_top_to_bottom() {
        let pts = golden_sphere(100);
        assert_eq!(pts.len(), 100);
        assert!(pts.iter().all(|p| (p.length() - 1.0).abs() < 1e-5));
        assert_eq!(pts[0].y, 1.0);
        assert_eq!(pts[99].y, -1.0);
        assert!(golden_sphere(1).len() == 1 && golden_sphere(0).is_empty());
    }
}
