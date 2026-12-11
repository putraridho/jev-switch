//! The history chart as plain values (DESIGN 9.4): a `HistorySeries` goes in; the step lines,
//! the band of rollups, the axis words and the warn and critical lines come out, every
//! position a fraction of the plot so the view only scales them to its box. A window's reset
//! only ends a run: the design draws no line for it.

use jev_usage_core::ipc::{Currency, HistoryRange, HistorySeries, SeriesUnit};
use jev_usage_core::text;
use waffle::geometry::{pt, Pt};

use super::copy::Clock;

/// The range control's choices, in order.
pub const RANGES: [HistoryRange; 4] = [HistoryRange::Day, HistoryRange::Week, HistoryRange::Month, HistoryRange::Quarter];

/// The range control's label ("Day").
pub fn range_name(range: HistoryRange) -> &'static str {
    match range {
        HistoryRange::Day => "Day",
        HistoryRange::Week => "Week",
        HistoryRange::Month => "Month",
        HistoryRange::Quarter => "Quarter",
    }
}

/// One run of readings without a gap or a reset.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    /// The step line: the value holds until the next reading, then steps.
    pub line: Vec<Pt>,
    /// The lo..hi outline of rollups, closed; `None` when every point is exact.
    pub band: Option<Vec<Pt>>,
}

impl Run {
    /// The soft fill under the line: the line, down to the baseline and back.
    pub fn area(&self) -> Vec<Pt> {
        let mut area = self.line.clone();
        if let (Some(first), Some(last)) = (self.line.first().copied(), self.line.last().copied()) {
            area.push(pt(last.x, 1.0));
            area.push(pt(first.x, 1.0));
        }
        area
    }
}

/// A word on an axis, at a fraction of the plot (from the top for values, from the left for
/// times).
#[derive(Clone, Debug, PartialEq)]
pub struct Tick {
    /// Where.
    pub at: f32,
    /// "50%", "$18.40", "8:33 PM", "13 Dec 12:33".
    pub label: String,
}

/// Which level a threshold line marks.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Level {
    /// The warn mark (the stale colour).
    Warn,
    /// The critical mark (the alert colour).
    Critical,
}

/// A dashed level line with its word.
#[derive(Clone, Debug, PartialEq)]
pub struct Threshold {
    /// From the top of the plot.
    pub at: f32,
    /// "warn 80%".
    pub label: String,
    /// Which.
    pub level: Level,
}

/// A window meter's thresholds in basis points.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Levels {
    /// The warn mark.
    pub warn_bp: u16,
    /// The critical mark.
    pub critical_bp: u16,
}

/// What the chart draws.
#[derive(Clone, Debug, PartialEq)]
pub struct Chart {
    /// One per run of readings.
    pub runs: Vec<Run>,
    /// The value words, bottom (0) first.
    pub y_ticks: Vec<Tick>,
    /// The time words, oldest first.
    pub x_ticks: Vec<Tick>,
    /// Critical, then warn; none for a balance.
    pub thresholds: Vec<Threshold>,
}

/// How the chart is asked for: the meter's levels (window) or currency (balance), the range,
/// and whether the axes are sparse (a narrow chart keeps three words a side).
#[derive(Clone, Copy, Debug)]
pub struct Ask {
    /// A window's levels; `None` for a balance.
    pub levels: Option<Levels>,
    /// A balance's currency.
    pub currency: Currency,
    /// The span.
    pub range: HistoryRange,
    /// Fewer axis words.
    pub narrow: bool,
}

/// A step between two "nice" numbers at or above `raw`.
fn nice_step(raw: f64) -> f64 {
    if raw <= 0.0 || !raw.is_finite() {
        return 1.0;
    }
    let power = 10f64.powf(raw.log10().floor());
    let unit = raw / power;
    let nice = if unit <= 1.0 {
        1.0
    } else if unit <= 2.0 {
        2.0
    } else if unit <= 5.0 {
        5.0
    } else {
        10.0
    };
    nice * power
}

/// The top of the value axis: 100 % for usage, the next nice step above the data for money.
fn top(series: &HistorySeries) -> f64 {
    if series.unit == SeriesUnit::BasisPoints {
        return 10_000.0;
    }
    let highest = series.points.iter().map(|p| p.hi.max(p.v)).max().unwrap_or(0);
    if highest <= 0 {
        return 1.0;
    }
    let highest = highest as f64;
    let step = nice_step(highest / 4.0);
    (highest / step).ceil() * step
}

/// A value as the axis words it: "50%" or "$18.40".
fn value_label(series: &HistorySeries, value: f64, currency: Currency) -> String {
    match series.unit {
        SeriesUnit::BasisPoints => format!("{}%", (value / 100.0).round()),
        SeriesUnit::Micros => text::money(value.round() as i64, currency),
    }
}

/// A moment as the time axis words it: a time of day for a day, else a date.
fn moment_label(seconds: u64, range: HistoryRange, clock: &Clock<'_>) -> String {
    match range {
        HistoryRange::Day => clock.time_of_day(seconds.saturating_mul(1000)),
        _ => clock.moment(seconds),
    }
}

/// Builds the drawing for `series`.
pub fn chart(series: &HistorySeries, ask: Ask, clock: &Clock<'_>) -> Chart {
    let span = series.to.saturating_sub(series.from).max(1) as f64;
    let top = top(series);
    let x = |t: u64| ((t.saturating_sub(series.from)) as f64 / span).min(1.0) as f32;
    let y = |v: i64| (1.0 - (v as f64).clamp(0.0, top) / top) as f32;

    // A hole longer than `gap_s` is a gap, never interpolated; a reset starts a new run, so a
    // window's climb ends at its peak instead of dropping a line to zero.
    let mut groups: Vec<Vec<&jev_usage_core::ipc::HistoryPoint>> = Vec::new();
    for point in &series.points {
        let joins = groups.last().and_then(|run| run.last()).is_some_and(|last| {
            let gap = series.gap_s > 0 && point.t.saturating_sub(last.t) > series.gap_s;
            let reset = series.resets.iter().any(|&r| r > last.t && r <= point.t);
            !gap && !reset
        });
        match groups.last_mut() {
            Some(run) if joins => run.push(point),
            _ => groups.push(vec![point]),
        }
    }
    let step = |values: &mut dyn Iterator<Item = (u64, i64)>| {
        let mut line: Vec<Pt> = Vec::new();
        for (t, v) in values {
            if let Some(last) = line.last().copied() {
                line.push(pt(x(t), last.y));
            }
            line.push(pt(x(t), y(v)));
        }
        line
    };
    let runs = groups
        .iter()
        .map(|run| {
            let line = step(&mut run.iter().map(|p| (p.t, p.v)));
            let band = run.iter().any(|p| p.lo != p.hi).then(|| {
                let mut outline = step(&mut run.iter().map(|p| (p.t, p.hi)));
                let mut lower = step(&mut run.iter().map(|p| (p.t, p.lo)));
                lower.reverse();
                outline.extend(lower);
                outline
            });
            Run { line, band }
        })
        .collect();

    let steps: u32 = if ask.narrow { 2 } else { 4 };
    let y_ticks = (0..=steps)
        .map(|i| {
            let value = top / f64::from(steps) * f64::from(i);
            Tick { at: y(value.round() as i64), label: value_label(series, value, ask.currency) }
        })
        .collect();
    let times: u32 = if ask.narrow { 2 } else { 3 };
    let x_ticks = (0..=times)
        .map(|i| {
            let seconds = series.from as f64 + span / f64::from(times) * f64::from(i);
            let seconds = seconds.round() as u64;
            Tick { at: x(seconds), label: moment_label(seconds, ask.range, clock) }
        })
        .collect();
    let thresholds = ask
        .levels
        .map(|levels| {
            let line = |bp: u16, level: Level, word: &str| Threshold {
                at: y(i64::from(bp)),
                label: format!("{word} {}%", (u32::from(bp) + 50) / 100),
                level,
            };
            vec![line(levels.critical_bp, Level::Critical, "critical"), line(levels.warn_bp, Level::Warn, "warn")]
        })
        .unwrap_or_default();
    Chart { runs, y_ticks, x_ticks, thresholds }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::copy::tests::clock;
    use jev_usage_core::ipc::{HistoryPoint, ProviderKey, WindowKind};
    use jev_usage_core::meter::MeterId;

    fn point(t: u64, v: i64) -> HistoryPoint {
        HistoryPoint { t, v, lo: v, hi: v }
    }

    fn series(unit: SeriesUnit, points: Vec<HistoryPoint>, resets: Vec<u64>) -> HistorySeries {
        HistorySeries {
            provider: ProviderKey::Claude,
            meter_id: MeterId::Window(WindowKind::FiveHour),
            from: 0,
            to: 1000,
            unit,
            points,
            gap_s: 100,
            resets,
        }
    }

    fn window(narrow: bool) -> Ask {
        Ask {
            levels: Some(Levels { warn_bp: 8000, critical_bp: 9500 }),
            currency: Currency::Usd,
            range: HistoryRange::Week,
            narrow,
        }
    }

    #[test]
    fn a_gap_and_a_reset_each_start_a_new_run() {
        let points = vec![point(0, 1000), point(50, 2000), point(400, 3000), point(450, 500), point(500, 900)];
        let chart = chart(&series(SeriesUnit::BasisPoints, points, vec![440]), window(false), &clock());
        let lengths: Vec<usize> = chart.runs.iter().map(|run| run.line.len()).collect();
        // [0, 50] holds then steps (3 vertices); [400] alone (1); [450, 500] (3).
        assert_eq!(lengths, vec![3, 1, 3]);
        let first = &chart.runs[0].line;
        assert_eq!(first[1], pt(0.05, 0.9), "the value holds until the next reading");
        assert_eq!(first[2], pt(0.05, 0.8));
        assert!(chart.runs.iter().all(|run| run.band.is_none()));
    }

    #[test]
    fn usage_runs_to_a_hundred_percent_with_its_levels() {
        let chart = chart(&series(SeriesUnit::BasisPoints, vec![point(0, 5000)], vec![]), window(false), &clock());
        let words: Vec<&str> = chart.y_ticks.iter().map(|t| t.label.as_str()).collect();
        assert_eq!(words, ["0%", "25%", "50%", "75%", "100%"]);
        assert_eq!(chart.y_ticks[0].at, 1.0);
        assert_eq!(chart.x_ticks.len(), 4);
        let words: Vec<&str> = chart.thresholds.iter().map(|l| l.label.as_str()).collect();
        assert_eq!(words, ["critical 95%", "warn 80%"]);
        let at: Vec<f32> = chart.thresholds.iter().map(|l| l.at).collect();
        assert!((at[0] - 0.05).abs() < 1e-6 && (at[1] - 0.2).abs() < 1e-6, "{at:?}");
    }

    #[test]
    fn a_narrow_chart_keeps_three_words_a_side() {
        let chart = chart(&series(SeriesUnit::BasisPoints, vec![point(0, 5000)], vec![]), window(true), &clock());
        assert_eq!(chart.y_ticks.len(), 3);
        assert_eq!(chart.x_ticks.len(), 3);
    }

    #[test]
    fn money_tops_out_at_a_nice_step_and_has_no_levels() {
        // $25.30 at the top: a quarter is $6.33, the nice step $10, so the axis ends at $30.
        let mut ask = window(false);
        ask.levels = None;
        let points = vec![HistoryPoint { t: 0, v: 18_400_000, lo: 18_000_000, hi: 25_300_000 }];
        let chart = chart(&series(SeriesUnit::Micros, points, vec![]), ask, &clock());
        assert_eq!(chart.y_ticks.last().map(|t| t.label.as_str()), Some("$30.00"));
        assert!(chart.thresholds.is_empty());
        assert!(chart.runs[0].band.is_some());
    }

    #[test]
    fn a_day_reads_times_and_longer_ranges_read_dates() {
        let clock = clock();
        let now = clock.now.seconds().0;
        let mut day = series(SeriesUnit::BasisPoints, vec![], vec![]);
        day.from = now - 86_400;
        day.to = now;
        let mut ask = window(false);
        ask.range = HistoryRange::Day;
        let words: Vec<String> = chart(&day, ask, &clock).x_ticks.into_iter().map(|t| t.label).collect();
        assert_eq!(words, ["2:16 PM", "10:16 PM", "6:16 AM", "2:16 PM"]);
        let mut week = day.clone();
        week.from = now - 7 * 86_400;
        let words: Vec<String> = chart(&week, window(false), &clock).x_ticks.into_iter().map(|t| t.label).collect();
        assert_eq!(words.first().map(String::as_str), Some("7 Dec 2:16 PM"));
        assert_eq!(words.last().map(String::as_str), Some("today 2:16 PM"));
    }

    #[test]
    fn the_area_closes_on_the_baseline() {
        let run = Run { line: vec![pt(0.0, 0.5), pt(0.5, 0.5), pt(0.5, 0.2)], band: None };
        assert_eq!(run.area().last().copied(), Some(pt(0.0, 1.0)));
    }
}
