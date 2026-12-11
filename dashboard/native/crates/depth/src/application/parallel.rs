//! Projecting a big field of dots on several threads. The dots of a field are independent, so
//! the field is cut into runs, each run is projected into its own draw list, and the lists are
//! joined in order: the result is exactly what one thread would have made.

use std::ops::Range;
use std::sync::OnceLock;

use crate::domain::draw::DrawList;
use crate::domain::points::{Lens, Points};

/// The fewest dots worth a thread of their own (a thread costs about as much as projecting this
/// many dots).
pub const MIN_RUN: usize = 8_192;

/// The most threads one field uses.
const MOST: usize = 8;

/// How many threads the machine offers (`FLASHBOARD_THREADS` overrides it; 1 turns threads off).
fn available() -> usize {
    static COUNT: OnceLock<usize> = OnceLock::new();
    *COUNT.get_or_init(|| {
        let asked = std::env::var("FLASHBOARD_THREADS").ok().and_then(|n| n.parse::<usize>().ok());
        asked.or_else(|| std::thread::available_parallelism().ok().map(|n| n.get())).unwrap_or(1).clamp(1, MOST)
    })
}

/// How `len` dots are cut for `threads` threads, each run at least [`MIN_RUN`] long (one run
/// when the field is small). Pure.
pub fn runs(len: usize, threads: usize) -> Vec<Range<usize>> {
    let parts = threads.min(len / MIN_RUN).max(1);
    let each = len.div_ceil(parts);
    (0..parts).map(|i| (i * each).min(len)..((i + 1) * each).min(len)).collect()
}

/// The draw lists the extra threads fill, kept from frame to frame so nothing is allocated
/// once they have grown.
#[derive(Debug, Default)]
pub struct Spare(Vec<DrawList>);

/// Projects `pts` through `lens` into `out`, in order, on as many threads as the field is
/// worth. `spare` holds the extra threads' lists.
pub fn render(lens: &Lens, pts: &Points, out: &mut DrawList, spare: &mut Spare) {
    let runs = runs(pts.len(), available());
    let Some((first, rest)) = runs.split_first().filter(|(_, rest)| !rest.is_empty()) else {
        return lens.render(pts, out);
    };
    spare.0.resize_with(rest.len(), DrawList::default);
    for part in &mut spare.0 {
        part.clear();
        part.set_blend(out.mode);
    }
    std::thread::scope(|scope| {
        for (part, run) in spare.0.iter_mut().zip(rest) {
            scope.spawn(move || lens.render_range(pts, run.clone(), part));
        }
        lens.render_range(pts, first.clone(), out);
    });
    for part in &mut spare.0 {
        out.append(part);
    }
}

/// Calls `work(start, run)` on each run of `items` (`start` is the run's first index in
/// `items`), on as many threads as `items` is worth; small slices are one call on this thread.
pub fn each_run<T: Send>(items: &mut [T], work: impl Fn(usize, &mut [T]) + Sync) {
    let runs = runs(items.len(), available());
    let work = &work;
    if runs.len() == 1 {
        return work(0, items);
    }
    std::thread::scope(|scope| {
        let mut rest = items;
        for run in runs {
            let (head, tail) = std::mem::take(&mut rest).split_at_mut(run.len());
            rest = tail;
            scope.spawn(move || work(run.start, head));
        }
    });
}

/// Sets `out[i] = value(i)` for every `i`, on as many threads as `out` is worth.
pub fn fill(out: &mut [f32], value: impl Fn(usize) -> f32 + Sync) {
    each_run(out, |start, run| {
        for (k, o) in run.iter_mut().enumerate() {
            *o = value(start + k);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::camera::Camera;
    use crate::domain::fog::Fog;
    use crate::domain::vec3::Vec3;

    #[test]
    fn small_fields_stay_on_one_thread_and_big_ones_split_evenly() {
        assert_eq!(runs(100, 8), vec![0..100]);
        assert_eq!(runs(MIN_RUN * 2 - 1, 8), vec![0..MIN_RUN * 2 - 1]);
        let cut = runs(MIN_RUN * 4, 8);
        assert_eq!(cut.len(), 4);
        assert_eq!(cut.iter().map(|r| r.len()).sum::<usize>(), MIN_RUN * 4);
        assert!(cut.windows(2).all(|w| w[0].end == w[1].start));
        assert_eq!(runs(MIN_RUN * 8, 2).len(), 2);
        assert!(runs(0, 4).iter().all(|r| r.is_empty()));
    }

    #[test]
    fn fill_sets_every_slot_whatever_the_threads() {
        let mut out = vec![0.0f32; MIN_RUN * 3 + 5];
        fill(&mut out, |i| i as f32 * 0.5);
        assert!(out.iter().enumerate().all(|(i, v)| *v == i as f32 * 0.5));
        let mut few = vec![0.0f32; 7];
        fill(&mut few, |i| i as f32);
        assert_eq!(few, [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
    }

    #[test]
    fn threads_make_exactly_what_one_thread_makes() {
        let mut pts = Points::default();
        let mut seed = 7u32;
        let mut next = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / 16_777_216.0
        };
        for _ in 0..MIN_RUN * 3 + 123 {
            pts.push(Vec3::new(next() * 20.0 - 10.0, next() * 20.0 - 10.0, next() * 20.0 - 10.0), 0.5 + next(), 0.2 + next() * 0.8, (next() * 3.0) as u8, next() > 0.9);
        }
        let lens = Lens::new(Camera::look_at(Vec3::new(0.0, 0.0, 14.0), Vec3::ZERO, 200.0, (200.0, 150.0)), Fog::CLEAR, 8.0);
        let mut one = DrawList::default();
        lens.render(&pts, &mut one);
        let (mut many, mut spare) = (DrawList::default(), Spare::default());
        // Run the split by hand: `available()` is the machine's, this test wants three runs.
        let cut = runs(pts.len(), 3);
        assert_eq!(cut.len(), 3);
        let mut parts: Vec<DrawList> = cut.iter().map(|_| DrawList::default()).collect();
        for (part, run) in parts.iter_mut().zip(&cut) {
            lens.render_range(&pts, run.clone(), part);
        }
        for part in &mut parts {
            many.append(part);
        }
        assert!(!one.is_empty());
        assert_eq!((one.x, one.y, one.size, one.alpha, one.ink), (many.x.clone(), many.y.clone(), many.size.clone(), many.alpha.clone(), many.ink.clone()));
        // And the real entry point agrees, whatever the machine offers.
        let mut through = DrawList::default();
        render(&lens, &pts, &mut through, &mut spare);
        let mut again = DrawList::default();
        lens.render(&pts, &mut again);
        assert_eq!((through.x, through.alpha), (again.x, again.alpha));
    }
}
