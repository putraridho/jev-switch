//! The pixel operations of Pillow the comparison relies on, with Pillow's exact integer and float steps.

/// An 8-bit RGB image, rows top to bottom.
pub struct Rgb {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}

const PRECISION_BITS: u32 = 22;

struct Taps {
    first: usize,
    weights: Vec<i64>,
}

fn bicubic(x: f64) -> f64 {
    const A: f64 = -0.5;
    let x = x.abs();
    if x < 1.0 {
        ((A + 2.0) * x - (A + 3.0)) * x * x + 1.0
    } else if x < 2.0 {
        (((x - 5.0) * x + 8.0) * x - 4.0) * A
    } else {
        0.0
    }
}

/// Pillow's `precompute_coeffs` for the bicubic filter, in its 22-bit fixed point.
fn taps(in_size: usize, out_size: usize) -> Vec<Taps> {
    let scale = in_size as f64 / out_size as f64;
    let filter_scale = scale.max(1.0);
    let support = 2.0 * filter_scale;
    let inv = 1.0 / filter_scale;
    (0..out_size)
        .map(|xx| {
            let center = (xx as f64 + 0.5) * scale;
            let first = ((center - support + 0.5) as i64).max(0) as usize;
            let last = (((center + support + 0.5) as i64).max(0) as usize).min(in_size);
            let mut k: Vec<f64> = (0..last.saturating_sub(first))
                .map(|x| bicubic((x as f64 + first as f64 - center + 0.5) * inv))
                .collect();
            let total: f64 = k.iter().sum();
            if total != 0.0 {
                k.iter_mut().for_each(|w| *w /= total);
            }
            let one = (1u64 << PRECISION_BITS) as f64;
            let weights = k
                .iter()
                .map(|w| if *w < 0.0 { (-0.5 + w * one) as i64 } else { (0.5 + w * one) as i64 })
                .collect();
            Taps { first, weights }
        })
        .collect()
}

fn clip8(sum: i64) -> u8 {
    (sum >> PRECISION_BITS).clamp(0, 255) as u8
}

impl Rgb {
    fn resample(&self, len: usize, horizontal: bool) -> Rgb {
        let (width, height) = if horizontal { (len, self.height) } else { (self.width, len) };
        let in_len = if horizontal { self.width } else { self.height };
        let taps = taps(in_len, len);
        let mut data = vec![0u8; width * height * 3];
        for y in 0..height {
            for x in 0..width {
                let (t, base) = if horizontal { (&taps[x], y * self.width) } else { (&taps[y], x) };
                let step = if horizontal { 1 } else { self.width };
                for c in 0..3 {
                    let mut sum = 1i64 << (PRECISION_BITS - 1);
                    for (i, w) in t.weights.iter().enumerate() {
                        sum += self.data[(base + (t.first + i) * step) * 3 + c] as i64 * w;
                    }
                    data[(y * width + x) * 3 + c] = clip8(sum);
                }
            }
        }
        Rgb { width, height, data }
    }

    /// `Image.resize(size)` with Pillow's default bicubic filter: horizontal pass, then vertical, 8 bits between.
    pub fn resize(&self, width: usize, height: usize) -> Rgb {
        let mut img = Rgb { width: self.width, height: self.height, data: self.data.clone() };
        if width != img.width {
            img = img.resample(width, true);
        }
        if height != img.height {
            img = img.resample(height, false);
        }
        img
    }

    /// `ImageChops.difference(self, other).convert("L")`: Pillow's luma of the per-channel absolute differences.
    pub fn luma_difference(&self, other: &Rgb) -> Vec<u8> {
        self.data
            .as_chunks::<3>()
            .0
            .iter()
            .zip(other.data.as_chunks::<3>().0)
            .map(|(a, b)| {
                let d = |i: usize| a[i].abs_diff(b[i]) as u32;
                ((d(0) * 19595 + d(1) * 38470 + d(2) * 7471 + 0x8000) >> 16) as u8
            })
            .collect()
    }

    /// `Image.blend(self, white, alpha)`: Pillow's single-precision interpolation, truncated.
    pub fn blend_white(&self, alpha: f32) -> Rgb {
        let data = self.data.iter().map(|&v| ((255.0 - v as f32) * alpha + v as f32) as u8).collect();
        Rgb { width: self.width, height: self.height, data }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: usize, h: usize, v: u8) -> Rgb {
        Rgb { width: w, height: h, data: vec![v; w * h * 3] }
    }

    #[test]
    fn resize_keeps_a_flat_colour() {
        let r = solid(7, 5, 123).resize(3, 9);
        assert_eq!((r.width, r.height), (3, 9));
        assert!(r.data.iter().all(|&v| v == 123));
    }

    #[test]
    fn luma_uses_pillows_weights_and_rounding() {
        let a = Rgb { width: 1, height: 1, data: vec![255, 255, 255] };
        let b = solid(1, 1, 0);
        assert_eq!(a.luma_difference(&b), [255]);
        let c = Rgb { width: 1, height: 1, data: vec![1, 0, 0] };
        assert_eq!(c.luma_difference(&b), [0]);
        let d = Rgb { width: 1, height: 1, data: vec![0, 1, 0] };
        assert_eq!(d.luma_difference(&b), [1]);
    }

    #[test]
    fn blend_with_white_truncates() {
        let r = solid(1, 1, 0).blend_white(0.7);
        assert_eq!(r.data, [178, 178, 178]);
        assert_eq!(solid(1, 1, 255).blend_white(0.7).data, [255, 255, 255]);
    }
}
