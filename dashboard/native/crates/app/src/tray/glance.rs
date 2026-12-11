//! The tray window's numbers ("Tray window · 360×480"): each plan provider's windows as a
//! small waffle and a big number with the window and when it resets ("5-hour · 16:00"),
//! then one line per other provider with a figure ("DeepSeek  CN¥ 132.40"). Built from the
//! Usage page's model, so both say the same thing; pure, with time passed in.

use flashboard_usage::domain::copy::Clock;
use flashboard_usage::domain::model::{self, Page, Provider};
use flashboard_usage::domain::waffle::Waffle;
use jev_usage_core::ipc::{MeterView, Phase, ProviderKey, Settings, Snapshot, UsageView};
use jev_usage_core::text;
use jev_usage_core::time::UnixSeconds;

/// One window: its waffle, its number and its line.
#[derive(Clone, Debug, PartialEq)]
pub struct Gauge {
    /// The dots.
    pub waffle: Waffle,
    /// "62%", "—" for an ended window, "…" while checking.
    pub value: String,
    /// "5-hour · 16:00".
    pub caption: String,
    /// The number and its line in the alert colour.
    pub alert: bool,
}

/// A plan provider: its name, its plan and its windows.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// Which.
    pub key: ProviderKey,
    /// "Claude".
    pub name: &'static str,
    /// "Max 5x".
    pub plan: Option<String>,
    /// Its windows, two to a row.
    pub gauges: Vec<Gauge>,
}

/// Another provider with one figure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// Which.
    pub key: ProviderKey,
    /// "DeepSeek".
    pub name: &'static str,
    /// "CN¥ 132.40", or a window's "18%".
    pub figure: String,
    /// The figure in the alert colour.
    pub alert: bool,
}

/// Everything the tray window lists.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Glance {
    /// Claude and Codex.
    pub plans: Vec<Plan>,
    /// The others that have a figure.
    pub lines: Vec<Line>,
}

/// When a window resets, as short as the tray window has room for: "16:00" within a day,
/// "Fri" within the week, "2 Dec" after; empty when unknown or past.
pub fn short_reset(at: Option<u64>, clock: &Clock<'_>) -> String {
    let now = clock.now.seconds();
    let Some(at) = at.filter(|at| *at > now.0) else {
        return String::new();
    };
    let words = text::tray_reset(UnixSeconds(at), now, clock.local, clock.hour);
    // `tray_reset` says "Thu 02:00" within the week; the weekday alone is enough here.
    match at.saturating_sub(now.0) {
        86_400..=518_399 => words.split_whitespace().next().unwrap_or_default().to_owned(),
        _ => words,
    }
}

/// The reset moment and phase of each window meter of `key`'s reading, in reading order.
fn windows(snapshot: &Snapshot, key: ProviderKey) -> Vec<(Option<u64>, Phase)> {
    let reading = snapshot.providers.iter().find(|p| p.provider == key).and_then(|p| match &p.usage {
        UsageView::Known { reading } | UsageView::Stale { reading, .. } => Some(reading),
        _ => None,
    });
    reading
        .map(|r| {
            r.meters
                .iter()
                .filter_map(|m| match m {
                    MeterView::Window { resets_at, phase, .. } => Some((*resets_at, *phase)),
                    MeterView::Balance { .. } => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

fn plan(provider: Provider, snapshot: &Snapshot, clock: &Clock<'_>) -> Plan {
    let resets = windows(snapshot, provider.key);
    let gauges = provider
        .meters
        .into_iter()
        .enumerate()
        .map(|(index, meter)| {
            let (at, phase) = resets.get(index).copied().unwrap_or((None, Phase::Current));
            let when = if phase == Phase::Elapsed { "ended".to_owned() } else { short_reset(at, clock) };
            let caption = if when.is_empty() { meter.window.clone() } else { format!("{} · {when}", meter.window) };
            Gauge { waffle: meter.waffle, value: meter.value.unwrap_or_else(|| "…".to_owned()), caption, alert: meter.alert }
        })
        .collect();
    Plan { key: provider.key, name: provider.name, plan: provider.plan, gauges }
}

fn line(provider: &Provider) -> Option<Line> {
    if let Some(balance) = &provider.balance {
        return Some(Line { key: provider.key, name: provider.name, figure: balance.amount.clone(), alert: balance.low });
    }
    let meter = provider.meters.first()?;
    Some(Line { key: provider.key, name: provider.name, figure: meter.value.clone()?, alert: meter.alert })
}

/// What the tray window lists for `snapshot`; `None` before the service's first snapshot.
pub fn glance(snapshot: Option<&Snapshot>, settings: &Settings, clock: &Clock<'_>) -> Option<Glance> {
    let snapshot = snapshot?;
    Some(match model::page(Some(snapshot), settings, clock) {
        Page::Loading => return None,
        Page::Empty => Glance::default(),
        Page::Shown { plans, others, .. } => Glance {
            lines: others.iter().filter_map(line).collect(),
            plans: plans.into_iter().map(|p| plan(p, snapshot, clock)).collect(),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use flashboard_usage::application::ports::{Time, UsageFeed};
    use flashboard_usage::infrastructure::fixture::{DesignTime, DesignUsage, Scenario};
    use jev_usage_core::ipc::HourCycle;

    fn clock(time: &DesignTime) -> Clock<'_> {
        Clock { now: time.now(), local: time.local(), hour: HourCycle::H24 }
    }

    #[test]
    fn a_reset_is_a_time_today_a_weekday_this_week_then_a_date() {
        let time = DesignTime;
        let c = clock(&time);
        let now = c.now.seconds().0;
        assert_eq!(short_reset(None, &c), "");
        assert_eq!(short_reset(Some(now - 60), &c), "", "a past reset says nothing");
        let soon = short_reset(Some(now + 3_600), &c);
        assert!(soon.contains(':') && !soon.contains(' '), "{soon}");
        let week = short_reset(Some(now + 3 * 86_400), &c);
        assert!(!week.contains(':') && week.len() == 3, "{week}");
        let later = short_reset(Some(now + 20 * 86_400), &c);
        assert!(!later.contains(':'), "{later}");
    }

    #[test]
    fn the_samples_give_every_plan_two_windows_and_a_balance_line() {
        let usage = DesignUsage::new(Scenario::Normal);
        let time = DesignTime;
        let g = glance(usage.snapshot().as_ref(), &usage.settings(), &clock(&time)).unwrap_or_default();
        assert_eq!(g.plans.iter().map(|p| p.name).collect::<Vec<_>>(), ["Claude", "Codex", "Antigravity"]);
        assert!(g.plans.iter().all(|p| p.gauges.len() == 2));
        let first = &g.plans[0].gauges[0];
        assert!(first.caption.starts_with("5-hour · "), "{}", first.caption);
        assert!(first.value.ends_with('%'));
        assert!(g.lines.iter().any(|l| l.name == "DeepSeek"), "{:?}", g.lines);
    }

    #[test]
    fn nothing_is_listed_before_the_first_snapshot() {
        let time = DesignTime;
        assert_eq!(glance(None, &Settings::defaults(), &clock(&time)), None);
    }
}
