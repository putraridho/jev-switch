//! The menu bar icon: the Flashboard mark (`src-tauri/icons/icon.svg`) as a flat outline glyph,
//! drawn in pure integer arithmetic. Both shells (the Tauri app and the GPUI app) show this one
//! asset. Only its alpha carries the shape, so macOS draws it as a template image (white on a
//! dark menu bar, black on a light one); on hosts without templates it shows white.
//!
//! Sized like the system's own menu bar icons: the host fits the image to an 18 pt slot in the
//! 22 pt bar, and the mark fills 13 pt of it, so a solid square never outweighs its neighbours.
//! At [`SIZE`] (the slot at 2x) every edge lands on a whole pixel and the outline is 1 pt.
//!
//! The mark on its 32-unit square, corners rounded to 4 units: an outline 2.5 units thick, and
//! inside it the corner triangle (u + v < 8), the band (16 <= u + v < 24) and the far half
//! (u + v >= 32) filled, so the two diagonal gaps still read.

/// The pixel size both shells render the icon at: the 18 pt menu bar slot at 2x.
pub const SIZE: u32 = 36;

/// White; the alpha is the coverage.
const INK: [u8; 3] = [255, 255, 255];
/// Samples per pixel along each axis (anti-aliasing).
const SUB: i64 = 4;
/// The clear margin on each side, as a fraction of the image: 2.5 of 18 pt.
const MARGIN: (i64, i64) = (5, 36);
/// The outline's inner edge and the corner radii, in 64ths of the mark (the 32-unit square at 2x).
const STROKE: i64 = 5;
const OUTER_RADIUS: i64 = 8;
const INNER_RADIUS: i64 = OUTER_RADIUS - STROKE;
/// The mark's full span in the same 64ths.
const SPAN: i64 = 64;

/// The icon as RGBA bytes, `size * size * 4` long; integer arithmetic only.
pub fn render(size: u32) -> Vec<u8> {
    let n = usize::try_from(size).unwrap_or(0);
    let width = i64::from(size);
    let margin = width.saturating_mul(MARGIN.0).checked_div(MARGIN.1).unwrap_or(0);
    let mark = width.saturating_sub(margin.saturating_mul(2)).max(1);
    // Positions are in 1/(2 * SUB) of a pixel, so each sample sits at its centre.
    let unit = SUB.saturating_mul(2);
    let len = mark.saturating_mul(unit);
    let origin = margin.saturating_mul(unit);
    let samples = SUB.saturating_mul(SUB);

    let mut buf = vec![0_u8; n.saturating_mul(n).saturating_mul(4)];
    for y in 0..width {
        for x in 0..width {
            let mut hits = 0_i64;
            for sy in 0..SUB {
                for sx in 0..SUB {
                    let a = sample(x, sx, unit).saturating_sub(origin);
                    let b = sample(y, sy, unit).saturating_sub(origin);
                    if covered(a, b, len) {
                        hits = hits.saturating_add(1);
                    }
                }
            }
            if hits > 0 {
                let coverage = hits.saturating_mul(255).checked_div(samples).unwrap_or(255);
                let alpha = u8::try_from(coverage).unwrap_or(255);
                set_pixel(&mut buf, n, x, y, alpha);
            }
        }
    }
    buf
}

/// The centre of sample `s` of pixel `p`, in `unit`ths of a pixel.
fn sample(p: i64, s: i64, unit: i64) -> i64 {
    p.saturating_mul(unit)
        .saturating_add(s.saturating_mul(2))
        .saturating_add(1)
}

/// Whether the point (`a`, `b`) of the mark's square, `len` long, is inked.
fn covered(a: i64, b: i64, len: i64) -> bool {
    if !inside_rounded(a, b, len, 0, OUTER_RADIUS) {
        return false;
    }
    if !inside_rounded(a, b, len, STROKE, INNER_RADIUS) {
        return true;
    }
    // u + v on the 32-unit square, compared as (a + b) * 32 against t * len.
    let s = a.saturating_add(b).saturating_mul(32);
    let at = |t: i64| t.saturating_mul(len);
    s < at(8) || (s >= at(16) && s < at(24)) || s >= at(32)
}

/// Whether (`a`, `b`) is inside the square inset by `inset` on each side, its corners rounded
/// to `radius`; `inset` and `radius` are in 64ths of `len`.
fn inside_rounded(a: i64, b: i64, len: i64, inset: i64, radius: i64) -> bool {
    let scale = |t: i64| t.saturating_mul(len).checked_div(SPAN).unwrap_or(0);
    let lo = scale(inset);
    let hi = len.saturating_sub(lo);
    if a < lo || b < lo || a >= hi || b >= hi {
        return false;
    }
    let r = scale(radius);
    let near = lo.saturating_add(r);
    let far = hi.saturating_sub(r);
    let gap = |p: i64| {
        if p < near {
            near.saturating_sub(p)
        } else if p > far {
            p.saturating_sub(far)
        } else {
            0
        }
    };
    let (dx, dy) = (gap(a), gap(b));
    dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy)) <= r.saturating_mul(r)
}

fn set_pixel(buf: &mut [u8], n: usize, x: i64, y: i64, alpha: u8) {
    let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else {
        return;
    };
    if x >= n || y >= n {
        return;
    }
    let i = y.saturating_mul(n).saturating_add(x).saturating_mul(4);
    if let Some(px) = buf.get_mut(i..i.saturating_add(4)) {
        px.copy_from_slice(&[INK[0], INK[1], INK[2], alpha]);
    }
}
