//! Additive light without additive blending. On dark, the design lets overlapping dots add
//! up to brightness (canvas "lighter"); GPUI only blends over. Adding a dot of colour `c` at
//! opacity `a` onto a pixel of colour `d` gives `d + c a`; painting over gives
//! `d (1 - a) + c' a`. The two agree when `c' = c + d`. So this pass keeps a coarse picture
//! of the light already painted (a grid of cells, cleared and reused each frame), and for
//! every adding dot records the light under it (its "lift"); the painter then paints that dot
//! over in its palette colour plus the lift. Dense streams turn white-hot as they do on the
//! canvas; lone dots look as before.

use super::draw::{Blend, DrawList, Mark};

/// The most cells the grid keeps (a big drawing gets coarser cells, never more memory).
const MAX_CELLS: usize = 300_000;

/// The light picture and its cells.
#[derive(Clone, Debug, Default)]
pub struct Light {
    cols: usize,
    rows: usize,
    cell: f32,
    rgb: Vec<[f32; 3]>,
}

impl Light {
    /// An empty pass; its grid grows to the first drawing's size.
    pub fn new() -> Self {
        Self::default()
    }

    /// The side of a cell, in pixels, for the last drawing.
    pub fn cell(&self) -> f32 {
        self.cell
    }

    /// Fills `list.lift` for a `width` x `height` drawing on `ground`, with `palette` the
    /// colours `list.ink` indexes (red, green, blue, 0 to 1).
    pub fn run(&mut self, list: &mut DrawList, palette: &[[f32; 3]], ground: [f32; 3], width: f32, height: f32) {
        list.lift.clear();
        if !list.adds() || width < 1.0 || height < 1.0 {
            return;
        }
        let area = (width * height) as usize;
        self.cell = if area <= MAX_CELLS { 1.0 } else { ((area as f32 / MAX_CELLS as f32).sqrt()).ceil() };
        self.cols = (width / self.cell).ceil() as usize;
        self.rows = (height / self.cell).ceil() as usize;
        let n = self.cols * self.rows;
        self.rgb.clear();
        self.rgb.resize(n, ground);
        list.lift.reserve(list.len());
        let inv = 1.0 / self.cell;
        let cell_area = self.cell * self.cell;
        for i in 0..list.len() {
            let Some(&c) = palette.get(list.ink[i] as usize) else {
                list.lift.push([0.0; 3]);
                continue;
            };
            let (x, y, s, a) = (list.x[i], list.y[i], list.size[i], list.alpha[i]);
            let cx = (x * inv).floor();
            let cy = (y * inv).floor();
            let inside = cx >= 0.0 && cy >= 0.0 && (cx as usize) < self.cols && (cy as usize) < self.rows;
            let under = if inside { self.rgb[cy as usize * self.cols + cx as usize] } else { ground };
            let adds = list.blend[i] == Blend::Add;
            list.lift.push(if adds { under } else { [0.0; 3] });
            // The light this dot leaves, spread over the cells it covers.
            let covered = match list.mark[i] {
                Mark::Square => s * s,
                Mark::Disc => std::f32::consts::FRAC_PI_4 * s * s,
                Mark::Ring => std::f32::consts::PI * s * list.stroke[i],
                Mark::Triangle => 2.2 * s * s,
            };
            let reach = ((s * 0.5 * inv).floor() as isize).max(0);
            let cells = ((2 * reach + 1) * (2 * reach + 1)) as f32;
            let k = (a * covered / (cells * cell_area)).min(a);
            if k <= 0.0 {
                continue;
            }
            for gy in (cy as isize - reach)..=(cy as isize + reach) {
                if gy < 0 || gy as usize >= self.rows {
                    continue;
                }
                let row = gy as usize * self.cols;
                for gx in (cx as isize - reach)..=(cx as isize + reach) {
                    if gx < 0 || gx as usize >= self.cols {
                        continue;
                    }
                    let d = &mut self.rgb[row + gx as usize];
                    for ch in 0..3 {
                        d[ch] = if adds { (d[ch] + c[ch] * k).min(1.0) } else { d[ch] + (c[ch] - d[ch]) * k };
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GROUND: [f32; 3] = [0.08, 0.08, 0.09];
    const RED: [f32; 3] = [0.9, 0.43, 0.32];

    fn stack(n: usize, blend: Blend) -> DrawList {
        let mut list = DrawList::default();
        list.set_blend(blend);
        for _ in 0..n {
            list.dot(5.5, 5.5, 1.0, 0.5, 0, Mark::Square, 0.0);
        }
        list
    }

    #[test]
    fn a_lone_dot_lifts_by_the_ground_only() {
        let mut list = stack(1, Blend::Add);
        Light::new().run(&mut list, &[RED], GROUND, 20.0, 20.0);
        assert_eq!(list.lift, vec![GROUND]);
    }

    #[test]
    fn stacked_dots_add_up_toward_white() {
        let mut list = stack(12, Blend::Add);
        Light::new().run(&mut list, &[RED], GROUND, 20.0, 20.0);
        let last = list.lift[11];
        assert_eq!(last[0], 1.0);
        assert!(last[1] > 0.9 && last[2] > 0.9, "{last:?}");
        // Each lift is the light already there: rising dot by dot.
        assert!(list.lift.windows(2).all(|w| w[1][1] >= w[0][1]));
    }

    #[test]
    fn over_dots_get_no_lift_and_nothing_runs_without_adding_dots() {
        let mut list = stack(3, Blend::Over);
        Light::new().run(&mut list, &[RED], GROUND, 20.0, 20.0);
        assert!(list.lift.is_empty());
        let mut mixed = stack(2, Blend::Add);
        mixed.set_blend(Blend::Over);
        mixed.dot(5.5, 5.5, 1.0, 1.0, 0, Mark::Square, 0.0);
        mixed.set_blend(Blend::Add);
        mixed.dot(5.5, 5.5, 1.0, 0.5, 0, Mark::Square, 0.0);
        Light::new().run(&mut mixed, &[RED], GROUND, 20.0, 20.0);
        assert_eq!(mixed.lift[2], [0.0; 3]);
        // The opaque dot over reset the light to its own colour.
        assert!((mixed.lift[3][1] - RED[1]).abs() < 1e-6);
    }

    #[test]
    fn big_drawings_use_coarser_cells() {
        let mut list = stack(1, Blend::Add);
        let mut light = Light::new();
        light.run(&mut list, &[RED], GROUND, 1280.0, 800.0);
        assert_eq!(light.cell(), 2.0);
        light.run(&mut list, &[RED], GROUND, 280.0, 250.0);
        assert_eq!(light.cell(), 1.0);
    }
}
