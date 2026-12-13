//! The dashboard's summaries of the page: the window closest to its limit, what resets
//! today, which days the weekly windows reset, and the line each provider gets in the side
//! panel. Pure: they read the page's values and the clock.

use jev_usage_core::ipc::ProviderKey;
use jev_usage_core::time::UnixSeconds;

use super::copy::{Clock, WEEKDAYS};
use super::model::{Meter, Provider};

/// How many resets the "Next resets" list shows.
pub const RESETS_SHOWN: usize = 4;

/// The window the hero shows: the fullest one that has a number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Closest<'a> {
    /// Its provider.
    pub provider: &'a Provider,
    /// The window.
    pub meter: &'a Meter,
}

/// Whether a meter has a number to compare: read, and its window still open.
fn counted(meter: &Meter) -> bool {
    meter.value.as_deref().is_some_and(|value| value != "—")
}

/// The window closest to its limit across the plans; the first wins a tie.
pub fn closest(plans: &[Provider]) -> Option<Closest<'_>> {
    let mut best: Option<Closest<'_>> = None;
    for provider in plans {
        for meter in provider.meters.iter().filter(|m| counted(m)) {
            if best.is_none_or(|b| meter.waffle.used > b.meter.waffle.used) {
                best = Some(Closest { provider, meter });
            }
        }
    }
    best
}

/// One line of "Next resets".
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Reset {
    /// "4:30 PM".
    pub time: String,
    /// "Antigravity · Gemini 5-hour".
    pub label: String,
    /// "39%".
    pub value: String,
    /// The provider, to open its page.
    pub key: ProviderKey,
}

/// The windows that reset later today, soonest first, at most [`RESETS_SHOWN`].
pub fn resets_today(plans: &[Provider], clock: &Clock<'_>) -> Vec<Reset> {
    let now = clock.now.seconds();
    let today = clock.local.local(now);
    let mut found: Vec<(u64, Reset)> = plans
        .iter()
        .flat_map(|provider| provider.meters.iter().map(move |meter| (provider, meter)))
        .filter_map(|(provider, meter)| {
            let at = meter.resets_at?;
            let day = clock.local.local(UnixSeconds(at));
            let same_day = (day.year, day.month, day.day) == (today.year, today.month, today.day);
            (at > now.0 && same_day && counted(meter)).then(|| {
                (
                    at,
                    Reset {
                        time: clock.time_of_day(at * 1000),
                        label: format!("{} · {}", provider.name, meter.window),
                        value: meter.value.clone().unwrap_or_default(),
                        key: provider.key,
                    },
                )
            })
        })
        .collect();
    found.sort_by_key(|(at, _)| *at);
    found.into_iter().take(RESETS_SHOWN).map(|(_, reset)| reset).collect()
}

/// "The weekly windows reset on Mon, Wed and Sat.", from the open 7-day windows; `None`
/// when none says when.
pub fn weekly_days(plans: &[Provider], clock: &Clock<'_>) -> Option<String> {
    let mut days: Vec<u8> = plans
        .iter()
        .flat_map(|p| &p.meters)
        .filter(|m| m.window.ends_with("7-day"))
        .filter_map(|m| m.resets_at)
        .map(|at| clock.local.local(UnixSeconds(at)).weekday)
        .collect();
    days.sort_unstable();
    days.dedup();
    let names: Vec<&str> = days.iter().filter_map(|d| WEEKDAYS.get(usize::from(*d)).copied()).collect();
    match names.as_slice() {
        [] => None,
        [one] => Some(format!("The weekly window resets on {one}.")),
        [rest @ .., last] => Some(format!("The weekly windows reset on {} and {last}.", rest.join(", "))),
    }
}

/// A provider's line in the side panel.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PanelRow {
    /// The provider, to open its page; `None` for one with no usage source.
    pub key: Option<ProviderKey>,
    /// "Claude".
    pub name: &'static str,
    /// "84%", "$18.40", "No source", "…" while checking, "—" with nothing read.
    pub value: String,
    /// A window is past the warn mark, or a balance is low.
    pub hot: bool,
    /// Nothing to read: the dot is hollow and the name quiet.
    pub off: bool,
}

/// The side panel's provider lines: the plans, then the other providers, then those with
/// no source.
pub fn panel_rows(plans: &[Provider], others: &[Provider], unsupported: &[&'static str]) -> Vec<PanelRow> {
    let row = |p: &Provider| {
        let busiest = p.meters.iter().filter(|m| counted(m)).max_by_key(|m| m.waffle.used);
        let (value, off) = match (&p.balance, busiest) {
            (Some(balance), _) => (balance.amount.clone(), false),
            (None, Some(meter)) => (meter.value.clone().unwrap_or_default(), false),
            (None, None) if p.checking => ("…".to_owned(), false),
            (None, None) => ("—".to_owned(), true),
        };
        let hot = p.meters.iter().any(|m| m.alert) || p.balance.as_ref().is_some_and(|b| b.low);
        PanelRow { key: Some(p.key), name: p.name, value, hot, off }
    };
    plans
        .iter()
        .chain(others)
        .map(row)
        .chain(unsupported.iter().map(|name| PanelRow {
            key: None,
            name,
            value: "No source".to_owned(),
            hot: false,
            off: true,
        }))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::copy::tests::{clock, NOW_MS};
    use crate::domain::model::provider;
    use crate::domain::overview::tests::provider as view;
    use jev_usage_core::ipc::{
        Currency, LimitStatus, MeterView, Phase, ReadingView, Settings, Severity, UsageView, WindowKind,
    };
    use jev_usage_core::meter::MeterId;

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

    fn read(key: ProviderKey, meters: Vec<MeterView>) -> Provider {
        let usage = UsageView::Known { reading: ReadingView { observed_at: NOW_MS - 60_000, plan: None, meters } };
        provider(&view(key, usage), &Settings::defaults(), &clock())
    }

    fn plans() -> Vec<Provider> {
        vec![
            read(
                ProviderKey::Claude,
                vec![
                    window(WindowKind::FiveHour, 62, Severity::Ok, 2 * 3600 + 14 * 60),
                    window(WindowKind::SevenDay, 84, Severity::Warn, 3 * 86_400 + 6 * 3600),
                ],
            ),
            read(
                ProviderKey::Codex,
                vec![
                    window(WindowKind::FiveHour, 47, Severity::Ok, 3600),
                    window(WindowKind::SevenDay, 31, Severity::Ok, 86_400),
                ],
            ),
        ]
    }

    #[test]
    fn the_hero_is_the_fullest_window() {
        let plans = plans();
        let c = closest(&plans).unwrap();
        assert_eq!((c.provider.name, c.meter.window.as_str()), ("Claude", "7-day"));
        assert!(closest(&[]).is_none());
    }

    #[test]
    fn resets_today_are_soonest_first_and_stay_on_today() {
        let plans = plans();
        let resets = resets_today(&plans, &clock());
        let labels: Vec<&str> = resets.iter().map(|r| r.label.as_str()).collect();
        // Now is 2:16 PM; Codex resets at 3:16 PM and Claude at 4:30 PM. The rest are other days.
        assert_eq!(labels, ["Codex · 5-hour", "Claude · 5-hour"]);
        assert_eq!(resets[1].time, "4:30 PM");
        assert_eq!(resets[0].value, "47%");
    }

    #[test]
    fn the_weekly_days_are_named_in_week_order() {
        let plans = plans();
        // Now is Monday 14 Dec: Codex resets Tue, Claude Thu.
        assert_eq!(weekly_days(&plans, &clock()).as_deref(), Some("The weekly windows reset on Tue and Thu."));
        assert_eq!(weekly_days(&plans[..1], &clock()).as_deref(), Some("The weekly window resets on Thu."));
        assert_eq!(weekly_days(&[], &clock()), None);
    }

    #[test]
    fn the_panel_shows_each_providers_fullest_number() {
        let plans = plans();
        let checking = provider(&view(ProviderKey::Antigravity, UsageView::Pending), &Settings::defaults(), &clock());
        let deepseek = read(
            ProviderKey::DeepSeek,
            vec![MeterView::Balance {
                id: MeterId::Balance(Currency::Usd),
                currency: Currency::Usd,
                total_micros: 18_400_000,
                granted_micros: None,
                topped_up_micros: None,
                usable: true,
                severity: Severity::Ok,
            }],
        );
        let rows = panel_rows(&[plans[0].clone(), plans[1].clone(), checking], &[deepseek], &["Grok"]);
        let short: Vec<(&str, &str, bool, bool)> =
            rows.iter().map(|r| (r.name, r.value.as_str(), r.hot, r.off)).collect();
        assert_eq!(
            short,
            [
                ("Claude", "84%", true, false),
                ("Codex", "47%", false, false),
                ("Antigravity", "…", false, false),
                ("DeepSeek", "$18.40", false, false),
                ("Grok", "No source", false, true),
            ]
        );
        assert_eq!(rows[4].key, None);
    }
}
