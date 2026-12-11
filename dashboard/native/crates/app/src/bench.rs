//! Measuring the app: a timing loop for pure code ([`measure`]) and a frame probe for the
//! running window ([`probe`]), so every speed claim comes with a number.
//!
//! The frame probe puts a thin root around the window's own root view. Each frame it notes
//! when its `render` starts (the first thing a GPUI frame does) and, from a canvas painted
//! after the whole page, when the page's paint ends: render, layout, prepaint and paint of
//! every view, the CPU part of a frame. It asks for the next frame at once, so it measures as
//! fast as the platform hands out frames, and the gap between two frames is reported too.

use std::cell::{Cell, RefCell};
use std::hint::black_box;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{canvas, div, prelude::*, AnyView, AnyWindowHandle, App, Context, Window};

/// How long one sample of [`measure`] runs, about.
const SAMPLE: Duration = Duration::from_millis(20);
/// Samples per measurement; the median is reported.
const SAMPLES: usize = 11;
/// Frames drawn before the probe starts counting (fonts load, glyphs are rasterised, layout
/// caches fill).
pub const WARMUP_FRAMES: usize = 10;
/// How long [`run`] waits for the window to open.
pub const WINDOW_WAIT: Duration = Duration::from_secs(10);

/// What one measurement of pure code found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timing {
    /// What was measured.
    pub name: &'static str,
    /// Nanoseconds per call, the median sample.
    pub median_ns: f64,
    /// Nanoseconds per call, the fastest sample.
    pub min_ns: f64,
}

impl std::fmt::Display for Timing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:<48} {:>12} /call (min {})", self.name, nanos(self.median_ns), nanos(self.min_ns))
    }
}

/// `ns` with a unit a person reads at a glance: "840 ns", "12.4 µs", "3.10 ms".
pub fn nanos(ns: f64) -> String {
    match ns {
        ns if ns < 1_000.0 => format!("{ns:.0} ns"),
        ns if ns < 1_000_000.0 => format!("{:.1} µs", ns / 1_000.0),
        ns => format!("{:.2} ms", ns / 1_000_000.0),
    }
}

/// Times `f`: finds how many calls fill a sample, then takes [`SAMPLES`] samples. The result
/// of each call goes through `black_box`, so the optimiser cannot drop the work.
pub fn measure<R>(name: &'static str, mut f: impl FnMut() -> R) -> Timing {
    let mut calls: u64 = 1;
    loop {
        let start = Instant::now();
        for _ in 0..calls {
            black_box(f());
        }
        if start.elapsed() >= SAMPLE / 4 || calls >= 1 << 30 {
            break;
        }
        calls *= 2;
    }
    let calls = calls * 4;
    let mut per_call: Vec<f64> = (0..SAMPLES)
        .map(|_| {
            let start = Instant::now();
            for _ in 0..calls {
                black_box(f());
            }
            start.elapsed().as_nanos() as f64 / calls as f64
        })
        .collect();
    per_call.sort_by(f64::total_cmp);
    Timing { name, median_ns: per_call[SAMPLES / 2], min_ns: per_call[0] }
}

/// The frames a probe saw, after the warm-up.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frames {
    /// Render to end of paint, per frame.
    pub cpu: Vec<Duration>,
    /// Start of one frame to the start of the next.
    pub interval: Vec<Duration>,
}

/// One column of a frame report: the median, the 95th percentile and the worst.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spread {
    /// The median.
    pub p50: Duration,
    /// The 95th percentile.
    pub p95: Duration,
    /// The worst.
    pub max: Duration,
}

impl Spread {
    /// The spread of `samples` (all zero when there are none).
    pub fn of(samples: &[Duration]) -> Self {
        let mut sorted = samples.to_vec();
        sorted.sort_unstable();
        let at = |q: f64| sorted.get(((sorted.len().saturating_sub(1)) as f64 * q).round() as usize).copied().unwrap_or_default();
        Self { p50: at(0.5), p95: at(0.95), max: sorted.last().copied().unwrap_or_default() }
    }
}

impl std::fmt::Display for Spread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ns = |d: Duration| nanos(d.as_nanos() as f64);
        write!(f, "p50 {:>9}  p95 {:>9}  max {:>9}", ns(self.p50), ns(self.p95), ns(self.max))
    }
}

impl std::fmt::Display for Frames {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "frames   {}", self.cpu.len())?;
        writeln!(f, "cpu      {}", Spread::of(&self.cpu))?;
        write!(f, "interval {}", Spread::of(&self.interval))
    }
}

/// Called once with what the probe saw.
type Done = Box<dyn FnOnce(Frames, &mut App)>;

/// The root the probe puts around the window's own.
struct Probe {
    inner: AnyView,
    /// Frames still to draw, the warm-up included.
    left: usize,
    /// Frames counted after the warm-up.
    counted: usize,
    /// When the frame being drawn started rendering.
    started: Rc<Cell<Option<Instant>>>,
    frames: Rc<RefCell<Frames>>,
    done: Option<Done>,
}

impl Render for Probe {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = Instant::now();
        let counting = (1..=self.counted).contains(&self.left);
        if let Some(before) = self.started.replace(Some(now)).filter(|_| counting) {
            self.frames.borrow_mut().interval.push(now - before);
        }
        if self.left > 0 {
            self.left -= 1;
            window.request_animation_frame();
        } else if let Some(done) = self.done.take() {
            let frames = std::mem::take(&mut *self.frames.borrow_mut());
            cx.defer(move |cx| done(frames, cx));
        }
        let (started, frames) = (Rc::clone(&self.started), Rc::clone(&self.frames));
        let record = counting;
        div().relative().size_full().child(self.inner.clone()).child(
            canvas(|_, _, _| (), move |_, (), _, _| {
                if let (true, Some(at)) = (record, started.get()) {
                    frames.borrow_mut().cpu.push(at.elapsed());
                }
            })
            .absolute()
            .size_0(),
        )
    }
}

/// Draws `frames` frames of `window` (after [`WARMUP_FRAMES`]) as fast as the platform allows,
/// then calls `done` with what it saw. The window's root stays the same view throughout.
pub fn probe(window: AnyWindowHandle, frames: usize, cx: &mut App, done: impl FnOnce(Frames, &mut App) + 'static) -> gpui::Result<()> {
    window.update(cx, |inner, window, cx| {
        window.replace_root(cx, |_, _| Probe {
            inner,
            left: frames + WARMUP_FRAMES,
            counted: frames,
            started: Rc::default(),
            frames: Rc::new(RefCell::new(Frames { cpu: Vec::with_capacity(frames), interval: Vec::with_capacity(frames) })),
            done: Some(Box::new(done)),
        });
    })
}

/// Probes the app's first window for `frames` frames, prints the report on stdout and quits:
/// what `--bench-frames <n>` does. The window may open after this is called (GPUI opens it on
/// its own turn), so it is looked for until [`WINDOW_WAIT`] has passed.
pub fn run(cx: &mut App, frames: usize) {
    cx.spawn(async move |cx| {
        let started = Instant::now();
        let window = loop {
            match cx.update(|cx| cx.windows().into_iter().next()) {
                Some(window) => break Some(window),
                None if started.elapsed() < WINDOW_WAIT => cx.background_executor().timer(Duration::from_millis(20)).await,
                None => break None,
            }
        };
        cx.update(|cx| {
            let Some(window) = window else {
                eprintln!("flashboard: no window to probe");
                return cx.quit();
            };
            let probed = probe(window, frames, cx, |report, cx| {
                println!("{report}");
                cx.quit();
            });
            if let Err(error) = probed {
                eprintln!("flashboard: {error:#}");
                cx.quit();
            }
        });
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spread_reads_the_median_the_tail_and_the_worst() {
        let ms = |n: u64| Duration::from_millis(n);
        let samples: Vec<Duration> = (1..=100).map(ms).collect();
        let spread = Spread::of(&samples);
        assert_eq!(spread.p50, ms(51));
        assert_eq!(spread.p95, ms(95));
        assert_eq!(spread.max, ms(100));
        assert_eq!(Spread::of(&[]), Spread::default());
    }

    #[test]
    fn nanos_pick_a_readable_unit() {
        assert_eq!(nanos(840.0), "840 ns");
        assert_eq!(nanos(12_400.0), "12.4 µs");
        assert_eq!(nanos(3_100_000.0), "3.10 ms");
    }

    #[test]
    fn measure_reports_a_positive_time_for_real_work() {
        let timing = measure("sum", || (0..1000u64).sum::<u64>());
        assert!(timing.median_ns > 0.0 && timing.min_ns <= timing.median_ns);
    }
}
