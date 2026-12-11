//! Seeded randomness: the Park–Miller generator the design's mocks use, so the same seed
//! draws the same picture here as on the canvas, dot for dot.

/// A Park–Miller ("minimal standard") generator. `rnd` returns what the mocks'
/// `rnd()` returns for the same seed and call order.
#[derive(Clone, Debug)]
pub struct Seeded {
    state: u64,
}

const MODULUS: u64 = 2_147_483_647;
const MULTIPLIER: u64 = 16_807;

impl Seeded {
    /// A generator from a seed (1 to 2^31 - 2; 0 is taken as 1).
    pub fn new(seed: u64) -> Self {
        Self { state: (seed % MODULUS).max(1) }
    }

    /// The next number in [0, 1).
    pub fn rnd(&mut self) -> f64 {
        self.state = self.state * MULTIPLIER % MODULUS;
        (self.state as f64 - 1.0) / (MODULUS as f64 - 1.0)
    }

    /// A roughly normal number (mean 0, deviation about 1): the sum of four uniforms.
    pub fn gauss(&mut self) -> f64 {
        let sum = self.rnd() + self.rnd() + self.rnd() + self.rnd();
        (sum - 2.0) / 0.58
    }

    /// `rnd`, as `f32`.
    pub fn unit(&mut self) -> f32 {
        self.rnd() as f32
    }

    /// `gauss`, as `f32`.
    pub fn normal(&mut self) -> f32 {
        self.gauss() as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_mocks_sequence() {
        // seed = 7: 7 * 16807 = 117649, so the first value is 117648 / 2147483646.
        let mut r = Seeded::new(7);
        assert_eq!(r.rnd(), 117_648.0 / 2_147_483_646.0);
        let second = 117_649u64 * 16_807; // below the modulus
        assert_eq!(r.rnd(), (second as f64 - 1.0) / 2_147_483_646.0);
    }

    #[test]
    fn stays_in_range_and_repeats() {
        let mut a = Seeded::new(5);
        let mut b = Seeded::new(5);
        for _ in 0..10_000 {
            let x = a.rnd();
            assert!((0.0..1.0).contains(&x));
            assert_eq!(x, b.rnd());
        }
    }

    #[test]
    fn gauss_is_centred() {
        let mut r = Seeded::new(11);
        let mean = (0..20_000).map(|_| r.gauss()).sum::<f64>() / 20_000.0;
        assert!(mean.abs() < 0.03, "{mean}");
    }
}
