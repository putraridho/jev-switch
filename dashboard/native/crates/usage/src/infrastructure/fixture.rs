//! The design's sample providers (the "Usage · wide+" frame): Claude Max 5x at 62% and 84%,
//! Codex Plus at 31% and 47%, a DeepSeek balance, Antigravity signed out and Grok with no
//! source, read a minute ago, at a fixed moment in a fixed zone so every caption matches.

use std::sync::{Arc, Mutex};

use jev_usage_core::ipc::{
    CommandError, Currency, HistoryPoint, HistoryQuery, HistoryRange, HistorySeries, LimitStatus, MeterView, Phase,
    ProviderKey, ProviderView, ReadingView, RefreshView, SeriesUnit, Settings, Severity, Snapshot, Unavailable,
    UsageView, WindowKind,
};
use jev_usage_core::label::Label;
use jev_usage_core::meter::MeterId;
use jev_usage_core::text::{LocalStamp, LocalTime};
use jev_usage_core::time::{UnixMillis, UnixSeconds};

use crate::application::ports::{Changed, HistoryAnswer, Time, UsageActions, UsageFeed, UsageHistory};

/// Monday 14 Dec 2026, 2:16 PM in Jakarta (UTC+7).
pub const NOW_MS: u64 = 1_797_232_560_000;

/// The sample service. Clones share their state.
#[derive(Clone)]
pub struct DesignUsage {
    snapshot: Arc<Mutex<Snapshot>>,
    history_fails: bool,
}

impl Default for DesignUsage {
    fn default() -> Self {
        Self::new()
    }
}

impl DesignUsage {
    /// The design's providers.
    pub fn new() -> Self {
        Self { snapshot: Arc::new(Mutex::new(design_snapshot())), history_fails: false }
    }

    /// The same providers, with a history that cannot be read ("History failed").
    pub fn history_failing() -> Self {
        Self { history_fails: true, ..Self::new() }
    }
}

impl UsageFeed for DesignUsage {
    fn snapshot(&self) -> Option<Snapshot> {
        self.snapshot.lock().ok().map(|s| s.clone())
    }

    fn settings(&self) -> Settings {
        Settings { hour_cycle: jev_usage_core::ipc::HourCycle::H12, ..Settings::defaults() }
    }

    fn changed(&self) -> Changed {
        // The sample never changes.
        Box::pin(std::future::pending())
    }
}

impl UsageActions for DesignUsage {
    fn refresh_all(&self) {}

    fn retry(&self, _: ProviderKey) {}
}

impl UsageHistory for DesignUsage {
    fn history(&self, query: HistoryQuery) -> HistoryAnswer {
        let answer = if self.history_fails { Err(CommandError::Io) } else { Ok(design_history(&query)) };
        Box::pin(std::future::ready(answer))
    }
}

/// The frame's chart: 5-hour windows climbing to their peaks and resetting, a gap where the
/// computer slept, the current window at today's 62%; the 7-day window's slow climb to 84%;
/// a balance spent down from $25.30 to $18.40.
pub fn design_history(query: &HistoryQuery) -> HistorySeries {
    const H: u64 = 3600;
    const D: u64 = 86_400;
    let now = NOW_MS / 1000;
    let span = match query.range {
        HistoryRange::Day => D,
        HistoryRange::Week => 7 * D,
        HistoryRange::Month => 30 * D,
        HistoryRange::Quarter => 90 * D,
    };
    let from = now - span;
    // The windows' lengths and when the current one ends (the snapshot's resets).
    let (unit, length, current_end, now_value, peaks): (SeriesUnit, u64, u64, i64, &[i64]) = match &query.meter_id {
        MeterId::Window(WindowKind::SevenDay) => (SeriesUnit::BasisPoints, 7 * D, now + 3 * D + 6 * H, 8400, &[7100, 6600]),
        MeterId::Window(_) => (SeriesUnit::BasisPoints, 5 * H, now + 2 * H + 14 * 60, 6200, &[5200, 6000, 6800, 5200, 5400]),
        MeterId::Balance(_) => (SeriesUnit::Micros, 30 * D, now + 30 * D, 18_400_000, &[25_300_000]),
    };
    let step = (span / 240).max(length / 10).max(60);
    let asleep = (from + span * 4 / 10, from + span / 2);
    let mut points = Vec::new();
    let mut resets = Vec::new();
    let mut end = current_end;
    let mut index = 0usize;
    while end > from {
        let start = end.saturating_sub(length);
        if end <= now && end >= from {
            resets.push(end);
        }
        let peak = if end > now { now_value } else { peaks.get(index % peaks.len().max(1)).copied().unwrap_or(5000) };
        let last = end.min(now);
        let (low, high) = match unit {
            SeriesUnit::BasisPoints => (200, peak),
            SeriesUnit::Micros => (peak, 25_300_000),
        };
        let mut t = start.max(from);
        // A window that has ended has no reading at its reset: the next one starts there.
        let ended = end <= now;
        while t < last || (!ended && t == last) {
            if !(asleep.0..asleep.1).contains(&t) {
                // Usage climbs over its window; a balance is spent down.
                let done = i64::try_from((t - start) * 1000 / (last - start).max(1)).unwrap_or(1000);
                let v = match unit {
                    SeriesUnit::BasisPoints => low + (high - low) * done / 1000,
                    SeriesUnit::Micros => high - (high - low) * done / 1000,
                };
                points.push(HistoryPoint { t, v, lo: v, hi: v });
            }
            t += step;
        }
        end = start;
        index += 1;
    }
    points.sort_by_key(|p| p.t);
    resets.sort_unstable();
    HistorySeries {
        provider: ProviderKey::Claude,
        meter_id: query.meter_id.clone(),
        from,
        to: now,
        unit,
        points,
        gap_s: step * 3,
        resets,
    }
}

/// The fixed moment and zone.
#[derive(Clone, Copy, Debug, Default)]
pub struct DesignTime;

impl Time for DesignTime {
    fn now(&self) -> UnixMillis {
        UnixMillis(NOW_MS)
    }

    fn local(&self) -> &dyn LocalTime {
        &Jakarta
    }
}

/// UTC+7, no daylight saving.
#[derive(Clone, Copy, Debug, Default)]
pub struct Jakarta;

impl LocalTime for Jakarta {
    fn local(&self, at: UnixSeconds) -> LocalStamp {
        use chrono::{Datelike, TimeZone, Timelike};
        let seconds = i64::try_from(at.0).unwrap_or(0);
        let t = chrono::FixedOffset::east_opt(7 * 3600)
            .and_then(|zone| zone.timestamp_opt(seconds, 0).single())
            .unwrap_or_default()
            .naive_local();
        let small = |n: u32| u8::try_from(n).unwrap_or(0);
        LocalStamp {
            year: t.year(),
            month: small(t.month()),
            day: small(t.day()),
            weekday: small(t.weekday().num_days_from_monday()),
            hour: small(t.hour()),
            minute: small(t.minute()),
        }
    }
}

fn window(kind: WindowKind, used: u16, severity: Severity, resets_in_s: u64) -> MeterView {
    MeterView::Window {
        id: MeterId::Window(kind.clone()),
        window: kind,
        used_bp: used * 100,
        resets_at: Some(NOW_MS / 1000 + resets_in_s),
        status: LimitStatus::Allowed,
        severity,
        phase: Phase::Current,
    }
}

fn provider(key: ProviderKey, usage: UsageView) -> ProviderView {
    ProviderView {
        provider: key,
        enabled: true,
        usage,
        refresh: RefreshView {
            in_flight: false,
            last_attempt_at: Some(NOW_MS - 60_000),
            next_at: None,
            free_refresh: true,
            live_check: false,
            live_check_error: None,
        },
    }
}

fn known(plan: Option<&str>, meters: Vec<MeterView>) -> UsageView {
    UsageView::Known { reading: ReadingView { observed_at: NOW_MS - 60_000, plan: plan.and_then(Label::parse), meters } }
}

/// The frame's snapshot.
pub fn design_snapshot() -> Snapshot {
    const H: u64 = 3600;
    const D: u64 = 86_400;
    Snapshot {
        generated_at: NOW_MS,
        providers: vec![
            provider(
                ProviderKey::Claude,
                known(
                    Some("max_5x"),
                    vec![
                        window(WindowKind::FiveHour, 62, Severity::Ok, 2 * H + 14 * 60),
                        window(WindowKind::SevenDay, 84, Severity::Warn, 3 * D + 6 * H),
                    ],
                ),
            ),
            provider(
                ProviderKey::Codex,
                known(
                    Some("plus"),
                    vec![
                        window(WindowKind::FiveHour, 31, Severity::Ok, 3 * H + 40 * 60),
                        window(WindowKind::SevenDay, 47, Severity::Ok, 4 * D + 2 * H),
                    ],
                ),
            ),
            provider(
                ProviderKey::DeepSeek,
                known(
                    None,
                    vec![MeterView::Balance {
                        id: MeterId::Balance(Currency::Usd),
                        currency: Currency::Usd,
                        total_micros: 18_400_000,
                        granted_micros: None,
                        topped_up_micros: None,
                        usable: true,
                        severity: Severity::Ok,
                    }],
                ),
            ),
            provider(ProviderKey::Antigravity, UsageView::Unavailable { reason: Unavailable::NotLoggedIn }),
            provider(ProviderKey::Grok, UsageView::Unsupported),
        ],
        headline: None,
    }
}
