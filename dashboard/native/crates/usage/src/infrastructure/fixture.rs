//! The design's sample providers, at a fixed moment in a fixed zone so every caption matches.
//! The normal frame ("Usage · wide+"): Claude Max 5x at 62% and 84%, Codex Plus at 31% and
//! 47%, a DeepSeek balance, Antigravity signed out and Grok with no source, read a minute
//! ago. Each [`Scenario`] is another of the design's Usage frames.

use std::sync::{Arc, Mutex};

use jev_usage_core::ipc::{
    CommandError, Currency, Headline, HistoryPoint, HistoryQuery, HistoryRange, HistorySeries, LimitStatus, MeterView, Phase,
    ProviderKey, ProviderView, ReadingView, RefreshView, SeriesUnit, Settings, SettingsPatch, Setup, Severity, Snapshot,
    StaleCause, Unavailable,
    UsageView, WindowKind,
};
use jev_usage_core::label::Label;
use jev_usage_core::meter::MeterId;
use jev_usage_core::text::{LocalStamp, LocalTime};
use jev_usage_core::time::{UnixMillis, UnixSeconds};

use crate::application::ports::{
    Changed, HistoryAnswer, SettingsAnswer, Time, UsageActions, UsageFeed, UsageHistory, UsageSettings,
};

/// Monday 14 Dec 2026, 2:16 PM in Jakarta (UTC+7).
pub const NOW_MS: u64 = 1_797_232_560_000;

/// Which of the design's Usage frames the sample draws.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Scenario {
    /// "Usage · wide+": every provider read a minute ago.
    #[default]
    Normal,
    /// "Provider detail · History failed": the normal providers, with no history.
    HistoryFailed,
    /// "Usage stale": Claude quiet for two hours, Codex unreachable, a balance read 14 min ago.
    Stale,
    /// "Usage error": Claude offline before its first reading, DeepSeek's key refused.
    Error,
    /// "First run": nothing set up yet, Antigravity being checked.
    FirstRun,
    /// "Usage elapsed + refreshing": Claude's 5-hour window has ended, Codex and Antigravity
    /// are being checked for the first time, and every provider refreshes.
    ElapsedRefreshing,
    /// "Usage states · compact": an ended window, Codex unreachable, DeepSeek's key refused
    /// and Antigravity being checked, while every provider refreshes.
    Mixed,
    /// "State logged-out": Claude signed out, Codex read.
    LoggedOut,
    /// "State CLI-not-found": Claude's CLI isn't on this computer.
    NotInstalled,
    /// "State stale": Claude unreachable, its reading from two hours ago kept.
    ClaudeStale,
    /// "State offline": the computer is offline; every provider keeps its last reading.
    Offline,
    /// "State error": Claude had a problem on its side.
    ServerError,
    /// "States per provider": Claude stale, Codex signed out, DeepSeek failing on its side,
    /// Antigravity not installed.
    ProviderStates,
    /// "Provider setup · v1": Claude connected, Codex not installed, DeepSeek without a key,
    /// Antigravity signed out; each Retry moves a provider one setup step on, as if the user
    /// had run the command.
    Setup,
}

impl Scenario {
    /// Every scenario.
    pub const ALL: [Self; 14] = [
        Self::Normal,
        Self::HistoryFailed,
        Self::Stale,
        Self::Error,
        Self::FirstRun,
        Self::ElapsedRefreshing,
        Self::Mixed,
        Self::LoggedOut,
        Self::NotInstalled,
        Self::ClaudeStale,
        Self::Offline,
        Self::ServerError,
        Self::ProviderStates,
        Self::Setup,
    ];

    /// Its name on the command line.
    pub fn name(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::HistoryFailed => "history-failed",
            Self::Stale => "stale",
            Self::Error => "error",
            Self::FirstRun => "first-run",
            Self::ElapsedRefreshing => "elapsed-refreshing",
            Self::Mixed => "mixed",
            Self::LoggedOut => "logged-out",
            Self::NotInstalled => "not-installed",
            Self::ClaudeStale => "claude-stale",
            Self::Offline => "offline",
            Self::ServerError => "server-error",
            Self::ProviderStates => "provider-states",
            Self::Setup => "setup",
        }
    }

    /// The scenario with that name.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|scenario| scenario.name() == name)
    }
}

/// The sample service. Clones share their state.
#[derive(Clone)]
pub struct DesignUsage {
    snapshot: Arc<Mutex<Snapshot>>,
    settings: Arc<Mutex<Settings>>,
    history_fails: bool,
    setup_steps: bool,
}

impl DesignUsage {
    /// The design's providers as `scenario` draws them.
    pub fn new(scenario: Scenario) -> Self {
        Self {
            snapshot: Arc::new(Mutex::new(design_snapshot(scenario))),
            settings: Arc::new(Mutex::new(Settings {
                hour_cycle: jev_usage_core::ipc::HourCycle::H12,
                first_run_seen: scenario != Scenario::FirstRun,
                // The design's Phone frame shows phone answers on.
                phone_answers: true,
                ..Settings::defaults()
            })),
            history_fails: scenario == Scenario::HistoryFailed,
            setup_steps: scenario == Scenario::Setup,
        }
    }
}

impl Default for DesignUsage {
    fn default() -> Self {
        Self::new(Scenario::Normal)
    }
}

impl UsageFeed for DesignUsage {
    fn snapshot(&self) -> Option<Snapshot> {
        self.snapshot.lock().ok().map(|s| s.clone())
    }

    fn settings(&self) -> Settings {
        self.settings.lock().map(|s| s.clone()).unwrap_or_else(|_| Settings::defaults())
    }

    fn changed(&self) -> Changed {
        // The sample never changes.
        Box::pin(std::future::pending())
    }
}

impl UsageActions for DesignUsage {
    fn refresh_all(&self) {}

    fn retry(&self, key: ProviderKey) {
        if !self.setup_steps {
            return;
        }
        if let Ok(mut snapshot) = self.snapshot.lock() {
            if let Some(view) = snapshot.providers.iter_mut().find(|p| p.provider == key) {
                view.usage = states::set_up_one_step(key, &view.usage);
            }
        }
    }
}

impl UsageHistory for DesignUsage {
    fn history(&self, query: HistoryQuery) -> HistoryAnswer {
        let answer = if self.history_fails { Err(CommandError::Io) } else { Ok(design_history(&query)) };
        Box::pin(std::future::ready(answer))
    }
}

impl UsageSettings for DesignUsage {
    fn update(&self, patch: SettingsPatch) -> SettingsAnswer {
        // Kept in memory, checked like the service checks it.
        let answer = match self.settings.lock() {
            Ok(mut settings) => settings.apply(patch).inspect(|new| *settings = new.clone()),
            Err(_) => Err(CommandError::Internal),
        };
        Box::pin(std::future::ready(answer))
    }
}

/// The frame's chart: 5-hour windows climbing to their peaks and resetting, a gap where the
/// computer slept, the current window at today's 62%; the 7-day window's slow climb to 84%;
/// a balance spent down from $25.30 to $18.40.
pub fn design_history(query: &HistoryQuery) -> HistorySeries {
    if query.range == HistoryRange::Day && matches!(query.meter_id, MeterId::Window(WindowKind::FiveHour)) {
        return design_day(query);
    }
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

/// `UChart`'s day, as the detail frames draw it: five 5-hour windows from yesterday's 12:33 PM
/// to today's, climbing to 52, 60, 68, 52 and 54 %, the third after the computer slept (it
/// resumes at 48 %). Each span is a fraction of the day; each climb takes its steps at
/// `(i + 1) / (steps + 0.5)` of the span and holds to the span's end.
fn design_day(query: &HistoryQuery) -> HistorySeries {
    const PEAKS: [i64; 5] = [52, 60, 68, 52, 54];
    const SPANS: [(f64, f64); 5] = [(0.0, 0.2), (0.2, 0.4), (0.5, 0.6), (0.6, 0.8), (0.8, 1.0)];
    let to = NOW_MS / 1000 - (H + 43 * MIN);
    let from = to - D;
    let at = |fraction: f64| from + (fraction * D as f64).round() as u64;
    let mut points = Vec::new();
    let mut resets = Vec::new();
    for (k, (&(a, b), &peak)) in SPANS.iter().zip(&PEAKS).enumerate() {
        let (steps, start) = if k == 2 { (4, 48) } else { (9, 2) };
        let mut push = |t: u64, percent: f64| {
            let v = (percent * 100.0).round() as i64;
            points.push(HistoryPoint { t, v, lo: v, hi: v });
        };
        push(at(a), start as f64);
        let mut v = start as f64;
        for i in 0..steps {
            v = start as f64 + (peak - start) as f64 * f64::from(i + 1) / f64::from(steps);
            push(at(a + (b - a) * f64::from(i + 1) / (f64::from(steps) + 0.5)), v);
        }
        // The value holds to the span's end; the next window starts there, after its reset.
        push(at(b) - 1, v);
        if b < 1.0 && SPANS.get(k + 1).is_some_and(|next| next.0 == b) {
            resets.push(at(b));
        }
    }
    HistorySeries {
        provider: query.provider,
        meter_id: query.meter_id.clone(),
        from,
        to,
        unit: SeriesUnit::BasisPoints,
        points,
        gap_s: H,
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

const MIN: u64 = 60;
const H: u64 = 3600;
const D: u64 = 86_400;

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

/// A window that ended `ago_s` ago and has not restarted: it waits for the next request.
fn elapsed(kind: WindowKind, used: u16, ago_s: u64) -> MeterView {
    MeterView::Window {
        id: MeterId::Window(kind.clone()),
        window: kind,
        used_bp: used * 100,
        resets_at: Some(NOW_MS / 1000 - ago_s),
        status: LimitStatus::Allowed,
        severity: Severity::Ok,
        phase: Phase::Elapsed,
    }
}

fn balance(total_micros: i64) -> MeterView {
    MeterView::Balance {
        id: MeterId::Balance(Currency::Usd),
        currency: Currency::Usd,
        total_micros,
        granted_micros: None,
        topped_up_micros: None,
        usable: true,
        severity: Severity::Ok,
    }
}

fn provider(key: ProviderKey, usage: UsageView, refreshing: bool) -> ProviderView {
    ProviderView {
        provider: key,
        enabled: true,
        usage,
        refresh: RefreshView {
            in_flight: refreshing,
            last_attempt_at: Some(NOW_MS - MIN * 1000),
            next_at: None,
            free_refresh: true,
            live_check: false,
            live_check_error: None,
        },
    }
}

/// A reading taken `ago_s` ago.
fn reading(plan: Option<&str>, ago_s: u64, meters: Vec<MeterView>) -> ReadingView {
    ReadingView { observed_at: NOW_MS - ago_s * 1000, plan: plan.and_then(Label::parse), meters }
}

fn known(plan: Option<&str>, meters: Vec<MeterView>) -> UsageView {
    UsageView::Known { reading: reading(plan, MIN, meters) }
}

fn stale(reading: ReadingView, cause: StaleCause) -> UsageView {
    UsageView::Stale { since: reading.observed_at, reading, cause }
}

/// Claude and Codex as the design draws them in each state.
mod states {
    use super::*;

    pub fn claude() -> UsageView {
        known(
            Some("max_5x"),
            vec![
                window(WindowKind::FiveHour, 62, Severity::Ok, 2 * H + 14 * MIN),
                window(WindowKind::SevenDay, 84, Severity::Warn, 3 * D + 6 * H),
            ],
        )
    }

    /// Not used for two hours.
    pub fn claude_quiet() -> UsageView {
        stale(
            reading(
                Some("max_5x"),
                2 * H + 5 * MIN,
                vec![
                    window(WindowKind::FiveHour, 50, Severity::Ok, 2 * H + 14 * MIN),
                    window(WindowKind::SevenDay, 37, Severity::Ok, 2 * D + 15 * H),
                ],
            ),
            StaleCause::Quiet,
        )
    }

    /// Its 5-hour window ended at 12:23 PM.
    pub fn claude_elapsed() -> UsageView {
        known(
            Some("max_5x"),
            vec![elapsed(WindowKind::FiveHour, 62, H + 53 * MIN), window(WindowKind::SevenDay, 37, Severity::Ok, 2 * D + 15 * H)],
        )
    }

    pub fn codex() -> UsageView {
        known(
            Some("plus"),
            vec![
                window(WindowKind::FiveHour, 31, Severity::Ok, 3 * H + 40 * MIN),
                window(WindowKind::SevenDay, 47, Severity::Ok, 4 * D + 2 * H),
            ],
        )
    }

    /// Unreachable for two minutes, its last reading kept.
    pub fn codex_unreachable() -> UsageView {
        stale(
            reading(
                Some("plus"),
                2 * MIN,
                vec![
                    window(WindowKind::FiveHour, 23, Severity::Ok, 3 * H + 40 * MIN),
                    window(WindowKind::SevenDay, 61, Severity::Ok, 4 * D + 2 * H),
                ],
            ),
            StaleCause::Failing { reason: Unavailable::Offline },
        )
    }

    /// Unreachable for two hours, its last reading kept.
    pub fn claude_unreachable() -> UsageView {
        stale(
            reading(
                Some("max_5x"),
                2 * H,
                vec![
                    window(WindowKind::FiveHour, 62, Severity::Ok, 2 * H + 14 * MIN),
                    window(WindowKind::SevenDay, 84, Severity::Warn, 3 * D + 6 * H),
                ],
            ),
            StaleCause::Failing { reason: Unavailable::Offline },
        )
    }

    /// `usage`'s reading kept since 12:31 PM, while the computer is offline.
    pub fn offline(usage: UsageView) -> UsageView {
        match usage {
            UsageView::Known { reading } | UsageView::Stale { reading, .. } => stale(
                ReadingView { observed_at: NOW_MS - (H + 45 * MIN) * 1000, ..reading },
                StaleCause::Failing { reason: Unavailable::Offline },
            ),
            other => other,
        }
    }

    pub fn deepseek() -> UsageView {
        known(None, vec![balance(18_400_000)])
    }

    pub fn deepseek_refused() -> UsageView {
        UsageView::Unavailable { reason: Unavailable::Unauthorized }
    }

    /// The setup step after `usage`: installed, then signed in (a fresh 5-hour window at 0%),
    /// or a key added (refused first, then working).
    pub fn set_up_one_step(key: ProviderKey, usage: &UsageView) -> UsageView {
        match usage {
            UsageView::Unavailable { reason: Unavailable::NotInstalled } => UsageView::Unavailable { reason: Unavailable::NotLoggedIn },
            UsageView::Unavailable { reason: Unavailable::NotLoggedIn } => {
                known(if key == ProviderKey::Codex { Some("plus") } else { None }, vec![window(WindowKind::FiveHour, 0, Severity::Ok, 5 * H)])
            }
            UsageView::NotConfigured { setup: Setup::AddDeepSeekKey } => deepseek_refused(),
            UsageView::Unavailable { reason: Unavailable::Unauthorized } => deepseek(),
            other => other.clone(),
        }
    }
}

/// Each provider's usage in `scenario`, in the design's order.
fn usages(scenario: Scenario) -> [(ProviderKey, UsageView); 5] {
    use states::*;
    let unavailable = |reason| UsageView::Unavailable { reason };
    let (claude, codex, deepseek, antigravity) = match scenario {
        Scenario::Normal | Scenario::HistoryFailed => (claude(), codex(), deepseek(), unavailable(Unavailable::NotLoggedIn)),
        Scenario::Stale => (
            claude_quiet(),
            codex_unreachable(),
            UsageView::Known { reading: reading(None, 14 * MIN, vec![balance(18_400_000)]) },
            unavailable(Unavailable::NotLoggedIn),
        ),
        Scenario::Error => (unavailable(Unavailable::Offline), codex(), deepseek_refused(), unavailable(Unavailable::NotLoggedIn)),
        Scenario::FirstRun => (
            UsageView::NotConfigured { setup: Setup::UseGateway },
            unavailable(Unavailable::NotLoggedIn),
            UsageView::NotConfigured { setup: Setup::AddDeepSeekKey },
            UsageView::Pending,
        ),
        Scenario::ElapsedRefreshing => (claude_elapsed(), UsageView::Pending, deepseek(), UsageView::Pending),
        Scenario::Mixed => (claude_elapsed(), codex_unreachable(), deepseek_refused(), UsageView::Pending),
        Scenario::LoggedOut => (unavailable(Unavailable::NotLoggedIn), codex(), deepseek(), unavailable(Unavailable::NotLoggedIn)),
        Scenario::NotInstalled => (unavailable(Unavailable::NotInstalled), codex(), deepseek(), unavailable(Unavailable::NotLoggedIn)),
        Scenario::ClaudeStale => (claude_unreachable(), codex(), deepseek(), unavailable(Unavailable::NotLoggedIn)),
        Scenario::Offline => (
            offline(claude()),
            offline(codex()),
            offline(deepseek()),
            unavailable(Unavailable::Offline),
        ),
        Scenario::ServerError => (unavailable(Unavailable::ServerError), codex(), deepseek(), unavailable(Unavailable::NotLoggedIn)),
        Scenario::ProviderStates => (
            claude_unreachable(),
            unavailable(Unavailable::NotLoggedIn),
            unavailable(Unavailable::ServerError),
            unavailable(Unavailable::NotInstalled),
        ),
        Scenario::Setup => (
            claude(),
            unavailable(Unavailable::NotInstalled),
            UsageView::NotConfigured { setup: Setup::AddDeepSeekKey },
            unavailable(Unavailable::NotLoggedIn),
        ),
    };
    [
        (ProviderKey::Claude, claude),
        (ProviderKey::Codex, codex),
        (ProviderKey::DeepSeek, deepseek),
        (ProviderKey::Antigravity, antigravity),
        (ProviderKey::Grok, UsageView::Unsupported),
    ]
}

/// The snapshot `scenario` draws.
pub fn design_snapshot(scenario: Scenario) -> Snapshot {
    let refreshing = matches!(scenario, Scenario::ElapsedRefreshing | Scenario::Mixed);
    let providers: Vec<ProviderView> = usages(scenario).into_iter().map(|(key, usage)| provider(key, usage, refreshing)).collect();
    let headline = headline(&providers);
    Snapshot { generated_at: NOW_MS, providers, headline }
}

/// The highest window of a live reading, as the service picks it for the tray and the backdrop.
fn headline(providers: &[ProviderView]) -> Option<Headline> {
    providers
        .iter()
        .filter_map(|item| match &item.usage {
            UsageView::Known { reading } => Some((item.provider, reading)),
            _ => None,
        })
        .flat_map(|(provider, reading)| {
            reading.meters.iter().filter_map(move |meter| match meter {
                MeterView::Window { id, used_bp, resets_at, severity, phase: Phase::Current, .. } => {
                    Some(Headline { provider, meter_id: id.clone(), used_bp: *used_bp, severity: *severity, resets_at: *resets_at })
                }
                _ => None,
            })
        })
        .max_by_key(|h| h.used_bp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::copy::tests::clock;
    use crate::domain::history::{self, Ask, Levels};
    use crate::domain::overview;

    #[test]
    fn every_scenario_reads_back_from_its_name() {
        for scenario in Scenario::ALL {
            assert_eq!(Scenario::parse(scenario.name()), Some(scenario));
        }
    }

    #[test]
    fn offline_keeps_every_reading_and_only_offline_is_offline() {
        assert!(overview::all_offline(&design_snapshot(Scenario::Offline)));
        assert!(!overview::all_offline(&design_snapshot(Scenario::ClaudeStale)));
    }

    #[test]
    fn the_day_chart_draws_the_designs_five_windows() {
        let query = HistoryQuery { provider: ProviderKey::Claude, meter_id: MeterId::Window(WindowKind::FiveHour), range: HistoryRange::Day };
        let series = design_history(&query);
        let ask = Ask { levels: Some(Levels { warn_bp: 8000, critical_bp: 9500 }), currency: Currency::Usd, range: HistoryRange::Day, narrow: false };
        let chart = history::chart(&series, ask, &clock());
        assert_eq!(chart.runs.len(), 5);
        let words: Vec<String> = chart.x_ticks.into_iter().map(|t| t.label).collect();
        assert_eq!(words, ["12:33 PM", "8:33 PM", "4:33 AM", "12:33 PM"]);
        // The sleep: nothing between 40% and 50% of the day.
        assert!((chart.runs[2].line[0].x - 0.5).abs() < 1e-3 && (chart.runs[1].line.last().map_or(0.0, |p| p.x) - 0.4).abs() < 1e-3);
    }
}
