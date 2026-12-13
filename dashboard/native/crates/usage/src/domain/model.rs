//! The page as plain values: what each column, meter and notice says. The views only lay
//! these out, so every rule about what to show is here and tested without a window.

use jev_usage_core::ipc::{
    Currency, MeterView, Phase, ProviderKey, ProviderView, ReadingView, Severity, Settings, Snapshot, StaleCause, UsageView,
};
use jev_usage_core::meter::MeterId;
use jev_usage_core::quantity::Percent;
use jev_usage_core::text;

use super::copy::{self, Clock, Notice};
use super::history::Levels;
use super::overview::{self, Arrangement};
use super::waffle::Waffle;

/// How a line under a meter is coloured.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tone {
    /// Muted text.
    Muted,
    /// The stale colour, with a clock.
    Stale,
}

/// One window meter.
#[derive(Clone, Debug, PartialEq)]
pub struct Meter {
    /// "5-hour".
    pub window: String,
    /// The dots.
    pub waffle: Waffle,
    /// "62%", "—" for an elapsed window, `None` while checking.
    pub value: Option<String>,
    /// The number in the alert colour.
    pub alert: bool,
    /// The "Near limit" badge beside the window's name.
    pub badge: bool,
    /// The quiet line.
    pub caption: String,
    /// The quiet line in a compact card ("Reset 12:23 PM" where the wider pages say
    /// "Reset today 12:23 PM").
    pub compact_caption: String,
    /// Its colour.
    pub tone: Tone,
    /// The detail card a pointer on the meter opens; `None` while nothing is read.
    pub detail: Option<copy::Detail>,
    /// When an open window resets, in Unix seconds; `None` while checking, once the window
    /// has ended, or when the service didn't say.
    pub resets_at: Option<u64>,
}

/// A balance figure.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Balance {
    /// "$18.40".
    pub amount: String,
    /// "Available" or "Not usable".
    pub caption: String,
    /// The amount in the alert colour.
    pub low: bool,
}

/// Why a provider has a line under its name.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Why {
    /// Its reading is old (the stale colour, a clock).
    Stale,
    /// It can't be read (a failure).
    Unavailable,
    /// It isn't set up yet.
    Setup,
}

/// A provider-level line under the name.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Banner {
    /// The sentence and the command to copy.
    pub notice: Notice,
    /// Why.
    pub why: Why,
    /// A "Hide in Settings" link: the provider will not get better by itself.
    pub hide: bool,
    /// A Retry button.
    pub retry: bool,
}

/// A meter whose history can be drawn: the detail page's meter choice.
#[derive(Clone, Debug, PartialEq)]
pub struct HistoryMeter {
    /// The service's key for it.
    pub id: MeterId,
    /// "5-hour", "Balance".
    pub name: String,
    /// A window's warn and critical marks; `None` for a balance.
    pub levels: Option<Levels>,
    /// A balance's currency.
    pub currency: Currency,
}

/// One provider: a plan column at the top, or a block under "Other providers".
#[derive(Clone, Debug, PartialEq)]
pub struct Provider {
    /// Which.
    pub key: ProviderKey,
    /// "Claude".
    pub name: &'static str,
    /// "Max 5x".
    pub plan: Option<String>,
    /// A stale or failure line.
    pub banner: Option<Banner>,
    /// Window meters.
    pub meters: Vec<Meter>,
    /// A balance.
    pub balance: Option<Balance>,
    /// Still asking for the first number.
    pub checking: bool,
    /// The meters of its latest reading, for the history.
    pub history: Vec<HistoryMeter>,
}

/// The whole page.
#[derive(Clone, Debug, PartialEq)]
pub enum Page {
    /// No snapshot yet.
    Loading,
    /// Every provider is hidden.
    Empty,
    /// The providers, in their places.
    Shown {
        /// Every read provider is failing because the computer is offline.
        offline: bool,
        /// Claude and Codex.
        plans: Vec<Provider>,
        /// The other providers with a source.
        others: Vec<Provider>,
        /// The names of the providers with no source, for one quiet block ("Grok, Antigravity").
        unsupported: Vec<&'static str>,
    },
}

/// Builds the page from the service's snapshot.
pub fn page(snapshot: Option<&Snapshot>, settings: &Settings, clock: &Clock<'_>) -> Page {
    let Some(snapshot) = snapshot else {
        return Page::Loading;
    };
    let Arrangement { meters, others, unsupported } = overview::arrange(snapshot);
    if meters.is_empty() && others.is_empty() && unsupported.is_empty() {
        return Page::Empty;
    }
    let offline = overview::all_offline(snapshot);
    let build = |item: &&ProviderView| {
        let mut p = provider(item, settings, clock);
        // Offline is app-wide: the page's one "Retry now" replaces each provider's Retry.
        if let Some(banner) = p.banner.as_mut().filter(|_| offline) {
            banner.retry = false;
        }
        p
    };
    Page::Shown {
        offline,
        plans: meters.iter().map(build).collect(),
        others: others.iter().map(build).collect(),
        unsupported: unsupported.iter().map(|item| copy::name(item.provider)).collect(),
    }
}

fn levels(settings: &Settings) -> (u8, u8) {
    let whole = |bp: u16| u8::try_from((bp + 50) / 100).unwrap_or(100);
    (whole(settings.warn_bp), whole(settings.critical_bp))
}

/// One provider's column or block.
pub fn provider(item: &ProviderView, settings: &Settings, clock: &Clock<'_>) -> Provider {
    let key = item.provider;
    let (warn_at, critical_at) = levels(settings);
    let reading: Option<&ReadingView> = match &item.usage {
        UsageView::Known { reading } | UsageView::Stale { reading, .. } => Some(reading),
        _ => None,
    };
    let failing = matches!(item.usage, UsageView::Stale { cause: StaleCause::Failing { .. }, .. });
    let banner = banner(item, clock);
    let mut meters = Vec::new();
    let mut balance = None;
    let mut history = Vec::new();
    let marks = Levels { warn_bp: settings.warn_bp, critical_bp: settings.critical_bp };
    match reading {
        Some(reading) => {
            for view in &reading.meters {
                match view {
                    MeterView::Window { id, window, used_bp, resets_at, severity, phase, .. } => {
                        history.push(HistoryMeter {
                            id: id.clone(),
                            name: text::window_name(window),
                            levels: Some(marks),
                            currency: Currency::Other,
                        });
                        let elapsed = *phase == Phase::Elapsed;
                        let raised = !failing && !elapsed && matches!(severity, Severity::Warn | Severity::Critical);
                        // A window that has ended is empty until the next request starts one.
                        let used = if elapsed { 0 } else { u8::try_from(used_bp / 100).unwrap_or(100) };
                        let caption = if failing {
                            copy::Caption::same_at_every_width(format!("Last good read {}", clock.age(reading.observed_at)))
                        } else {
                            copy::caption(*resets_at, elapsed, raised, warn_at, clock)
                        };
                        meters.push(Meter {
                            window: text::window_name(window),
                            waffle: Waffle { used, raised, stale: failing, pending: false, warn_at, critical_at },
                            value: Some(if elapsed {
                                "—".to_owned()
                            } else {
                                text::percent(Percent::from_basis_points(u32::from(*used_bp)))
                            }),
                            alert: raised,
                            badge: raised,
                            caption: caption.wide,
                            compact_caption: caption.compact,
                            tone: if failing { Tone::Stale } else { Tone::Muted },
                            detail: Some(copy::Detail {
                                used: copy::used_tenths(if elapsed { 0 } else { *used_bp }),
                                reset: resets_at.map_or_else(|| "Unknown".to_owned(), |at| copy::exact_reset(at, clock)),
                                status: match severity {
                                    Severity::Critical => "Critical",
                                    Severity::Warn => "Near limit",
                                    _ => "OK",
                                },
                                seen_at: clock.time_of_day(reading.observed_at),
                            }),
                            resets_at: if elapsed { None } else { *resets_at },
                        });
                    }
                    MeterView::Balance { id, currency, total_micros, usable, severity, .. } => {
                        history.push(HistoryMeter {
                            id: id.clone(),
                            name: "Balance".to_owned(),
                            levels: None,
                            currency: *currency,
                        });
                        balance = Some(Balance {
                            amount: text::money(*total_micros, *currency),
                            caption: copy::balance_caption(*usable, reading.observed_at, clock),
                            low: matches!(severity, Severity::Warn | Severity::Critical),
                        });
                    }
                }
            }
        }
        None => {
            let pending = matches!(item.usage, UsageView::Pending);
            for window in overview::expected_windows(key) {
                let caption = if pending { format!("Checking {}…", copy::name(key)) } else { "No reading yet".to_owned() };
                meters.push(Meter {
                    window: text::window_name(&window),
                    waffle: Waffle::pending(warn_at, critical_at),
                    value: None,
                    alert: false,
                    badge: false,
                    compact_caption: caption.clone(),
                    caption,
                    tone: Tone::Muted,
                    detail: None,
                    resets_at: None,
                });
            }
        }
    }
    Provider {
        key,
        name: copy::name(key),
        plan: reading.and_then(|r| r.plan.as_ref()).map(|label| text::plan_name(label.as_str())),
        banner,
        meters,
        balance,
        checking: matches!(item.usage, UsageView::Pending),
        history,
    }
}

fn banner(item: &ProviderView, clock: &Clock<'_>) -> Option<Banner> {
    let key = item.provider;
    match &item.usage {
        UsageView::Stale { cause, .. } => copy::stale_note(key, &item.usage, clock).map(|text| Banner {
            notice: Notice { text, command: None },
            why: Why::Stale,
            hide: false,
            retry: matches!(cause, StaleCause::Failing { .. }),
        }),
        UsageView::Unavailable { reason } => Some(Banner {
            notice: copy::unavailable(*reason, key),
            why: Why::Unavailable,
            hide: copy::hideable(*reason),
            retry: copy::retryable(*reason),
        }),
        UsageView::NotConfigured { setup } => {
            Some(Banner { notice: copy::setup(*setup, key), why: Why::Setup, hide: false, retry: false })
        }
        UsageView::Pending | UsageView::Known { .. } | UsageView::Unsupported => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::copy::tests::{clock, NOW_MS};
    use crate::domain::overview::tests::provider as view;
    use crate::domain::waffle::Cell;
    use jev_usage_core::ipc::{Currency, LimitStatus, Unavailable, WindowKind};
    use jev_usage_core::label::Label;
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

    fn known(meters: Vec<MeterView>, plan: Option<&str>) -> UsageView {
        UsageView::Known {
            reading: ReadingView { observed_at: NOW_MS - 60_000, plan: plan.and_then(Label::parse), meters },
        }
    }

    #[test]
    fn a_plan_column_shows_its_windows_and_the_near_limit_one_raised() {
        let item = view(
            ProviderKey::Claude,
            known(
                vec![
                    window(WindowKind::FiveHour, 62, Severity::Ok, 2 * 3600 + 14 * 60),
                    window(WindowKind::SevenDay, 84, Severity::Warn, 3 * 86_400 + 6 * 3600),
                ],
                Some("max_5x"),
            ),
        );
        let p = provider(&item, &Settings::defaults(), &clock());
        assert_eq!(p.plan.as_deref(), Some("Max 5x"));
        assert_eq!(p.meters[0].value.as_deref(), Some("62%"));
        assert!(!p.meters[0].badge);
        assert!(p.meters[1].badge && p.meters[1].alert);
        assert_eq!(p.meters[1].caption, "Past the 80% mark. Resets in 3d\u{a0}6h");
        assert_eq!(p.meters[1].waffle.cells()[81], Cell::Over);
    }

    #[test]
    fn without_a_reading_the_windows_keep_their_place() {
        let checking = provider(&view(ProviderKey::Codex, UsageView::Pending), &Settings::defaults(), &clock());
        assert_eq!(checking.meters.len(), 2);
        assert_eq!(checking.meters[0].caption, "Checking Codex…");
        assert!(checking.checking);
        let signed_out = provider(
            &view(ProviderKey::Codex, UsageView::Unavailable { reason: Unavailable::NotLoggedIn }),
            &Settings::defaults(),
            &clock(),
        );
        assert_eq!(signed_out.meters[0].caption, "No reading yet");
        let banner = signed_out.banner.unwrap();
        assert_eq!(banner.notice.command, Some("codex login"));
        assert!(banner.retry, "after `codex login`, Retry checks again");
    }

    #[test]
    fn a_failing_reading_is_kept_quietly_with_retry() {
        let usage = UsageView::Stale {
            reading: ReadingView {
                observed_at: NOW_MS - 3 * 60_000,
                plan: None,
                meters: vec![window(WindowKind::FiveHour, 90, Severity::Warn, 3600)],
            },
            since: NOW_MS,
            cause: StaleCause::Failing { reason: Unavailable::Offline },
        };
        let p = provider(&view(ProviderKey::Claude, usage), &Settings::defaults(), &clock());
        let meter = &p.meters[0];
        assert!(!meter.alert && meter.waffle.stale && meter.tone == Tone::Stale);
        assert_eq!(meter.caption, "Last good read 3m ago");
        let banner = p.banner.unwrap();
        assert!(banner.why == Why::Stale && banner.retry);
    }

    #[test]
    fn an_ended_window_drops_today_in_a_compact_card() {
        let ended = MeterView::Window {
            id: MeterId::Window(WindowKind::FiveHour),
            window: WindowKind::FiveHour,
            used_bp: 6200,
            resets_at: Some(NOW_MS / 1000 - 600),
            status: LimitStatus::Allowed,
            severity: Severity::Ok,
            phase: Phase::Elapsed,
        };
        let p = provider(&view(ProviderKey::Claude, known(vec![ended], None)), &Settings::defaults(), &clock());
        assert_eq!(p.meters[0].caption, "Reset today 2:06\u{a0}PM · waiting for your next request");
        assert_eq!(p.meters[0].compact_caption, "Reset 2:06\u{a0}PM · waiting for your next request");
    }

    #[test]
    fn offline_leaves_one_retry_for_the_whole_page() {
        let offline = UsageView::Stale {
            reading: ReadingView { observed_at: NOW_MS - 60_000, plan: None, meters: vec![] },
            since: NOW_MS,
            cause: StaleCause::Failing { reason: Unavailable::Offline },
        };
        let snapshot = Snapshot {
            generated_at: 0,
            providers: vec![view(ProviderKey::Claude, offline.clone()), view(ProviderKey::Codex, offline)],
            headline: None,
        };
        let Page::Shown { offline, plans, .. } = page(Some(&snapshot), &Settings::defaults(), &clock()) else {
            panic!("shown")
        };
        assert!(offline);
        assert!(plans.iter().all(|p| p.banner.as_ref().is_some_and(|b| !b.retry)));
    }

    #[test]
    fn balances_read_as_money() {
        let balance = MeterView::Balance {
            id: MeterId::Balance(Currency::Usd),
            currency: Currency::Usd,
            total_micros: 18_400_000,
            granted_micros: None,
            topped_up_micros: None,
            usable: true,
            severity: Severity::Ok,
        };
        let p = provider(&view(ProviderKey::DeepSeek, known(vec![balance], None)), &Settings::defaults(), &clock());
        assert_eq!(p.balance, Some(Balance { amount: "$18.40".to_owned(), caption: "Available".to_owned(), low: false }));
    }

    #[test]
    fn the_page_groups_and_says_when_it_is_empty_or_loading() {
        let settings = Settings::defaults();
        assert_eq!(page(None, &settings, &clock()), Page::Loading);
        let snapshot = Snapshot {
            generated_at: 0,
            providers: vec![view(ProviderKey::Grok, UsageView::Unsupported), view(ProviderKey::Claude, UsageView::Pending)],
            headline: None,
        };
        let Page::Shown { plans, unsupported, .. } = page(Some(&snapshot), &settings, &clock()) else {
            panic!("shown")
        };
        assert_eq!(plans.len(), 1);
        assert_eq!(unsupported, ["Grok"]);
        let hidden = Snapshot { providers: Vec::new(), ..snapshot };
        assert_eq!(page(Some(&hidden), &settings, &clock()), Page::Empty);
    }
}
