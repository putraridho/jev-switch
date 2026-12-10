//! The tray icon's pure rasteriser: the Flashboard mark (icons/icon.svg) as one flat white
//! silhouette. Only its alpha carries the shape, so macOS draws it as a template image (white
//! on a dark menu bar, black on a light one); on hosts without templates it shows white.
//!
//! The mark on its 32-unit square: a corner triangle (u + v < 8), a band (16 <= u + v < 24)
//! and the far triangle (u + v >= 32), the square's corners rounded to 3 units.

/// White; the alpha is the coverage.
const INK: [u8; 3] = [255, 255, 255];
/// Samples per pixel along each axis (anti-aliasing).
const SUB: i64 = 4;

/// The icon as RGBA bytes, `size * size * 4` long; integer arithmetic only.
pub fn render(size: u32) -> Vec<u8> {
    let n = usize::try_from(size).unwrap_or(64);
    let width = i64::from(size);
    // Breathing room around the mark, as other menu bar icons have.
    let margin = width / 16;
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

/// Whether the point (`a`, `b`) of the mark's square, `len` long, is inside the mark.
fn covered(a: i64, b: i64, len: i64) -> bool {
    if a < 0 || b < 0 || a >= len || b >= len {
        return false;
    }
    if !inside_rounded(a, b, len) {
        return false;
    }
    // u + v on the 32-unit square, compared as (a + b) * 32 against t * len.
    let s = a.saturating_add(b).saturating_mul(32);
    let at = |t: i64| t.saturating_mul(len);
    s < at(8) || (s >= at(16) && s < at(24)) || s >= at(32)
}

/// Whether (`a`, `b`) is inside the square with its corners rounded to 3 of its 32 units.
fn inside_rounded(a: i64, b: i64, len: i64) -> bool {
    let r = len.saturating_mul(3) / 32;
    let far = len.saturating_sub(r);
    let dx = if a < r { r.saturating_sub(a) } else if a > far { a.saturating_sub(far) } else { 0 };
    let dy = if b < r { r.saturating_sub(b) } else if b > far { b.saturating_sub(far) } else { 0 };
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

