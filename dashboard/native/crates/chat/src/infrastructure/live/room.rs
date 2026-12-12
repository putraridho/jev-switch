//! The rail's providers from the usage service's snapshot: how much of its fullest window
//! each has used, and a line about its plan and when the window resets.

use jev_usage_core::ipc::{MeterView, ProviderView, Setup, Snapshot, Unavailable, UsageView};
use jev_usage_core::text::{countdown, plan_name, provider_name, window_models, window_name, LocalTime};
use jev_usage_core::time::UnixSeconds;

use crate::domain::outcomes::{at_limit, models_at_limit, no_route, Banner, NoRoute, Unready};
use crate::domain::pick::Catalog;
use flashboard_usage::domain::copy::Clock;
use crate::domain::room::{without_reading, ProviderRoom};

/// What a provider that is not set up says.
pub const NOT_SIGNED_IN: &str = "Not signed in";

/// The windows that say whether a provider can take a turn: every window over all its models,
/// and, of the windows that count only some (Antigravity keeps Gemini and Claude/GPT apart),
/// those of the models with the most room. Auto still routes to those while the others are full.
fn deciding(meters: &[MeterView]) -> Vec<&MeterView> {
    let models = |meter: &MeterView| match meter {
        MeterView::Window { window, .. } => window_models(window),
        MeterView::Balance { .. } => None,
    };
    let used = |meter: &MeterView| match meter {
        MeterView::Window { used_bp, .. } => *used_bp,
        MeterView::Balance { .. } => 0,
    };
    let busiest = |pool: &str| meters.iter().filter(|meter| models(meter) == Some(pool)).map(used).max().unwrap_or(0);
    let roomiest = meters.iter().filter_map(models).min_by_key(|pool| busiest(pool));
    meters.iter().filter(|meter| models(meter).is_none() || models(meter) == roomiest).collect()
}

/// Some of `meters`' models are at their limit while others still have room: which are full,
/// when they are back, and which still take turns.
fn models_full(meters: &[MeterView]) -> Option<(&'static str, Option<u64>, &'static str)> {
    let open = deciding(meters).iter().find_map(|meter| match meter {
        MeterView::Window { window, .. } => window_models(window),
        MeterView::Balance { .. } => None,
    })?;
    meters.iter().find_map(|meter| match meter {
        MeterView::Window { window, used_bp, resets_at, .. } if *used_bp >= 10_000 => window_models(window).filter(|full| *full != open).map(|full| (full, *resets_at, open)),
        _ => None,
    })
}

/// The windows of a reading that decide whether it can take a turn ([`deciding`]) and the
/// percent of the fullest, with the soonest reset of it.
fn fullest(meters: &[MeterView]) -> Option<(u8, String, Option<u64>)> {
    deciding(meters)
        .into_iter()
        .filter_map(|meter| match meter {
            MeterView::Window { window, used_bp, resets_at, .. } => Some((*used_bp, window_name(window), *resets_at)),
            MeterView::Balance { .. } => None,
        })
        .max_by_key(|(used, ..)| *used)
        .map(|(used, window, resets)| (u8::try_from((u32::from(used) + 50) / 100).unwrap_or(100).min(100), window, resets))
}

/// `provider`'s room at `now` (milliseconds since the epoch).
fn room(provider: &ProviderView, now_ms: u64, catalog: &Catalog) -> ProviderRoom {
    let name = provider_name(provider.provider);
    // Without a reading, the chat service's word on the provider's CLI stands in for it.
    let unread = |line: &str| without_reading(name, catalog.providers.iter().find(|status| &*status.name == name), line);
    let now = UnixSeconds(now_ms / 1000);
    let reading = match &provider.usage {
        UsageView::Known { reading } | UsageView::Stale { reading, .. } => reading,
        UsageView::NotConfigured { .. } | UsageView::Unsupported => return unread(NOT_SIGNED_IN),
        UsageView::Pending => return ProviderRoom { name: name.into(), line: "Checking…".into(), used: None },
        UsageView::Unavailable { .. } => return unread("Can't be reached"),
    };
    let plan = reading.plan.as_ref().map(|label| plan_name(label.as_str()));
    match fullest(&reading.meters) {
        Some((used, window, resets)) => {
            let reset = resets.and_then(|at| countdown(UnixSeconds(at), now));
            let line = [plan, Some(window), reset].into_iter().flatten().collect::<Vec<_>>().join(" · ");
            ProviderRoom { name: name.into(), line: line.into(), used: Some(used) }
        }
        // A balance (DeepSeek): usable, with nothing to fill.
        None => {
            let usable = reading.meters.iter().any(|meter| matches!(meter, MeterView::Balance { usable: true, .. }));
            let line = plan.unwrap_or_else(|| "Balance".to_owned());
            ProviderRoom { name: name.into(), line: line.into(), used: usable.then_some(0) }
        }
    }
}

/// The banner for the first provider whose fullest window is full (as Svelte reads it: 100 %
/// of a window): when it is back, and where Auto sends turns meanwhile.
pub fn limit_banner(snapshot: &Snapshot, clock: &Clock<'_>, catalog: &Catalog) -> Option<Banner> {
    let full = |provider: &ProviderView| -> Option<Option<u64>> {
        let (UsageView::Known { reading } | UsageView::Stale { reading, .. }) = &provider.usage else { return None };
        deciding(&reading.meters)
            .into_iter()
            .filter_map(|meter| match meter {
                MeterView::Window { used_bp, resets_at, .. } if *used_bp >= 10_000 => Some(*resets_at),
                _ => None,
            })
            .min_by_key(|resets| resets.unwrap_or(u64::MAX))
    };
    let enabled = || snapshot.providers.iter().filter(|provider| provider.enabled);
    let Some((limited, resets_at)) = enabled().find_map(|provider| full(provider).map(|resets| (provider.provider, resets))) else {
        // No provider is out of room, but some of one's models may be.
        return enabled().find_map(|provider| {
            let (UsageView::Known { reading } | UsageView::Stale { reading, .. }) = &provider.usage else { return None };
            let (full, resets_at, open) = models_full(&reading.meters)?;
            Some(models_at_limit(provider.provider, full, open, resets_at, clock))
        });
    };
    let others: Vec<_> = enabled()
        .filter(|provider| provider.provider != limited && room(provider, clock.now.0, catalog).ready())
        .map(|provider| provider.provider)
        .collect();
    Some(at_limit(limited, resets_at, &others, clock))
}

/// Why `provider` cannot take a turn now, `None` when it can (or is not known yet).
fn unready(provider: &ProviderView) -> Option<Unready> {
    match &provider.usage {
        UsageView::Known { reading } | UsageView::Stale { reading, .. } => deciding(&reading.meters).into_iter().find_map(|meter| match meter {
            MeterView::Window { window, used_bp, resets_at, .. } if *used_bp >= 10_000 => Some(Unready::AtLimit { window: window.clone(), resets_at: *resets_at }),
            _ => None,
        }),
        UsageView::NotConfigured { setup: Setup::AddDeepSeekKey } => Some(Unready::NoKey),
        UsageView::NotConfigured { .. } | UsageView::Unsupported => Some(Unready::NotSignedIn),
        UsageView::Unavailable { reason: Unavailable::NotInstalled } => Some(Unready::NotInstalled),
        UsageView::Unavailable { reason: Unavailable::NotLoggedIn | Unavailable::Unauthorized } => Some(Unready::NotSignedIn),
        UsageView::Unavailable { .. } => Some(Unready::Offline),
        UsageView::Pending => None,
    }
}

/// The card for a turn nothing could take: every enabled provider that is not free, with its
/// reason, in the usage service's order. A provider whose usage can't be read but whose CLI
/// the chat service found ready (the Providers panel's "Ready · no usage reading") has no
/// reason to give, so it is left out rather than called not signed in.
pub fn no_route_card(snapshot: &Snapshot, clock: &Clock<'_>, catalog: &Catalog) -> NoRoute {
    let unread_but_ready = |provider: &ProviderView| {
        !matches!(provider.usage, UsageView::Known { .. } | UsageView::Stale { .. } | UsageView::Pending) && room(provider, clock.now.0, catalog).ready()
    };
    let reasons: Vec<_> = snapshot
        .providers
        .iter()
        .filter(|provider| provider.enabled && !unread_but_ready(provider))
        .filter_map(|provider| Some((provider.provider, unready(provider)?)))
        .collect();
    no_route(&reasons, clock)
}

/// Every provider the user has not hidden, in the usage service's order.
pub fn rooms(snapshot: &Snapshot, now_ms: u64, _local: &dyn LocalTime, catalog: &Catalog) -> Vec<ProviderRoom> {
    snapshot.providers.iter().filter(|provider| provider.enabled).map(|provider| room(provider, now_ms, catalog)).collect()
}

#[cfg(test)]
mod tests {
    use jev_usage_core::ipc::{LimitStatus, Phase, ReadingView, RefreshView, Severity, Unavailable, WindowKind};
    use jev_usage_core::label::Label;
    use jev_usage_core::meter::MeterId;
    use jev_usage_core::provider::ProviderKey;

    use super::*;

    fn refresh() -> RefreshView {
        RefreshView { in_flight: false, last_attempt_at: None, next_at: None, free_refresh: false, live_check: false, live_check_error: None }
    }

    fn window(used_bp: u16, kind: WindowKind, resets_at: Option<u64>) -> MeterView {
        MeterView::Window {
            id: MeterId::parse_key("w:5h").expect("a meter id"),
            window: kind,
            used_bp,
            resets_at,
            status: LimitStatus::Allowed,
            severity: Severity::Ok,
            phase: Phase::Current,
        }
    }

    fn known(provider: ProviderKey, plan: Option<&str>, meters: Vec<MeterView>) -> ProviderView {
        ProviderView {
            provider,
            enabled: true,
            usage: UsageView::Known { reading: ReadingView { observed_at: 0, plan: plan.and_then(Label::parse), meters } },
            refresh: refresh(),
        }
    }

    #[test]
    fn a_provider_shows_its_fullest_window_and_when_it_resets() {
        let meters = vec![window(3_100, WindowKind::SevenDay, Some(900_000)), window(6_449, WindowKind::FiveHour, Some(7_800))];
        let row = room(&known(ProviderKey::Claude, Some("max_5x"), meters), 0, &Catalog::default());
        assert_eq!(&*row.name, "Claude");
        assert_eq!(row.used, Some(64));
        assert_eq!(&*row.line, "Max 5x · 5-hour · 2h 10m");
        assert!(row.ready());
    }

    #[test]
    fn a_provider_that_is_not_set_up_or_not_known_yet_cannot_be_used() {
        let mut view = known(ProviderKey::Grok, None, Vec::new());
        view.usage = UsageView::NotConfigured { setup: jev_usage_core::ipc::Setup::AddDeepSeekKey };
        assert_eq!(room(&view, 0, &Catalog::default()).line.as_ref(), NOT_SIGNED_IN);
        view.usage = UsageView::Pending;
        assert_eq!(room(&view, 0, &Catalog::default()).used, None);
        view.usage = UsageView::Unavailable { reason: Unavailable::Offline };
        assert_eq!(room(&view, 0, &Catalog::default()).line.as_ref(), "Can't be reached");
    }

    #[test]
    fn a_provider_usage_cannot_read_but_whose_cli_answers_is_ready() {
        use crate::domain::pick::CatalogProvider;
        let mut view = known(ProviderKey::Codex, None, Vec::new());
        view.usage = UsageView::NotConfigured { setup: jev_usage_core::ipc::Setup::AddDeepSeekKey };
        let status = |ready: bool| Catalog {
            pin: Default::default(),
            providers: vec![CatalogProvider { name: "Codex".into(), ready, detail: "no login".into(), plan: Some("Plus".into()), models: Vec::new() }],
        };
        let row = room(&view, 0, &status(true));
        assert_eq!((&*row.line, row.ready()), ("Plus · no usage reading", true));
        assert_eq!(&*room(&view, 0, &status(false)).line, "No login");
        view.usage = UsageView::Unavailable { reason: Unavailable::Offline };
        assert!(room(&view, 0, &status(true)).ready());
        view.usage = UsageView::Pending;
        assert_eq!(&*room(&view, 0, &status(true)).line, "Checking…");
    }

    #[test]
    fn hidden_providers_are_left_out() {
        let mut hidden = known(ProviderKey::Codex, None, vec![window(100, WindowKind::FiveHour, None)]);
        hidden.enabled = false;
        let snapshot = Snapshot { generated_at: 1, providers: vec![known(ProviderKey::Claude, None, Vec::new()), hidden], headline: None };
        struct Utc;
        impl LocalTime for Utc {
            fn local(&self, _: UnixSeconds) -> jev_usage_core::text::LocalStamp {
                jev_usage_core::text::LocalStamp { year: 2026, month: 1, day: 1, weekday: 0, hour: 0, minute: 0 }
            }
        }
        assert_eq!(rooms(&snapshot, 0, &Utc, &Catalog::default()).len(), 1);
    }

    struct Noon;
    impl LocalTime for Noon {
        fn local(&self, _: UnixSeconds) -> jev_usage_core::text::LocalStamp {
            jev_usage_core::text::LocalStamp { year: 2026, month: 1, day: 1, weekday: 0, hour: 12, minute: 0 }
        }
    }

    fn banner(providers: Vec<ProviderView>) -> Option<Banner> {
        let clock = Clock { now: jev_usage_core::time::UnixMillis(0), local: &Noon, hour: jev_usage_core::ipc::HourCycle::H12 };
        limit_banner(&Snapshot { generated_at: 1, providers, headline: None }, &clock, &Catalog::default())
    }

    #[test]
    fn antigravity_with_only_its_claude_and_gpt_models_full_still_takes_turns() {
        let named = |label: &str| WindowKind::Named { label: Label::parse(label).expect("a label") };
        let agy = |gemini: u16, claude_gpt: u16| known(ProviderKey::Antigravity, None, vec![window(gemini, named("gemini_7d"), Some(3_600)), window(claude_gpt, named("claude_gpt_7d"), Some(3_600))]);
        let row = room(&agy(4_000, 10_000), 0, &Catalog::default());
        assert!(row.ready(), "its Gemini models still have room");
        assert_eq!((row.used, &*row.line), (Some(40), "Gemini 7-day · 1h 00m"));
        assert!(unready(&agy(4_000, 10_000)).is_none());
        let text = banner(vec![agy(4_000, 10_000)]).map(|b| b.text);
        assert_eq!(text.as_deref(), Some("Antigravity's Claude and GPT models are at their limit until 12:00 PM. Auto still sends turns to its Gemini models."));
        let both = banner(vec![agy(10_000, 10_000)]).map(|b| b.text);
        assert_eq!(both.as_deref(), Some("Antigravity is at its limit until 12:00 PM. Auto has no other provider to send turns to."));
        assert!(!room(&agy(10_000, 10_000), 0, &Catalog::default()).ready());
    }

    #[test]
    fn a_full_window_is_a_limit_and_the_others_take_the_turns() {
        let full = known(ProviderKey::Claude, None, vec![window(6_000, WindowKind::SevenDay, None), window(10_000, WindowKind::FiveHour, Some(3_600))]);
        let open = known(ProviderKey::Codex, None, vec![window(3_000, WindowKind::FiveHour, None)]);
        let text = banner(vec![full.clone(), open.clone()]).map(|b| b.text);
        assert_eq!(text.as_deref(), Some("Claude is at its limit until 12:00 PM. Auto sends turns to Codex."));
        assert_eq!(banner(vec![full.clone()]).map(|b| b.text).as_deref(), Some("Claude is at its limit until 12:00 PM. Auto has no other provider to send turns to."));
        assert!(banner(vec![open]).is_none(), "nothing is full");
        let mut hidden = full;
        hidden.enabled = false;
        assert!(banner(vec![hidden]).is_none());
    }

    #[test]
    fn the_no_route_card_gives_each_unready_provider_its_reason() {
        let clock = Clock { now: jev_usage_core::time::UnixMillis(0), local: &Noon, hour: jev_usage_core::ipc::HourCycle::H12 };
        let full = known(ProviderKey::Claude, None, vec![window(10_000, WindowKind::FiveHour, Some(3_600))]);
        let open = known(ProviderKey::Codex, None, vec![window(3_000, WindowKind::FiveHour, None)]);
        let mut key = known(ProviderKey::DeepSeek, None, Vec::new());
        key.usage = UsageView::NotConfigured { setup: jev_usage_core::ipc::Setup::AddDeepSeekKey };
        let mut missing = known(ProviderKey::Grok, None, Vec::new());
        missing.usage = UsageView::Unavailable { reason: Unavailable::NotInstalled };
        let mut offline = known(ProviderKey::Antigravity, None, Vec::new());
        offline.usage = UsageView::Unavailable { reason: Unavailable::Timeout };
        let mut hidden = known(ProviderKey::Claude, None, vec![window(10_000, WindowKind::FiveHour, None)]);
        hidden.enabled = false;
        let snapshot = Snapshot { generated_at: 1, providers: vec![full, open, key, missing, offline, hidden], headline: None };
        let card = no_route_card(&snapshot, &clock, &Catalog::default());
        assert_eq!(
            card.reasons,
            vec![
                ("Claude", "at its 5-hour limit · back at 12:00 PM".to_owned()),
                ("DeepSeek", "no API key".to_owned()),
                ("Grok", "not installed".to_owned()),
                ("Antigravity", "can't be reached".to_owned()),
            ]
        );
        assert_eq!(card.actions.first().map(|a| a.label.as_str()), Some("Send at 12:00 PM"));
    }

    #[test]
    fn the_no_route_card_does_not_call_a_ready_provider_without_a_reading_not_signed_in() {
        use crate::domain::pick::CatalogProvider;
        let clock = Clock { now: jev_usage_core::time::UnixMillis(0), local: &Noon, hour: jev_usage_core::ipc::HourCycle::H12 };
        let mut grok = known(ProviderKey::Grok, None, Vec::new());
        grok.usage = UsageView::Unsupported;
        let snapshot = Snapshot { generated_at: 1, providers: vec![grok], headline: None };
        let catalog = |ready: bool| Catalog {
            pin: Default::default(),
            providers: vec![CatalogProvider { name: "Grok".into(), ready, detail: "".into(), plan: None, models: Vec::new() }],
        };
        assert!(no_route_card(&snapshot, &clock, &catalog(true)).reasons.is_empty(), "the panel shows it Ready");
        assert_eq!(no_route_card(&snapshot, &clock, &catalog(false)).reasons, vec![("Grok", "not signed in".to_owned())]);
    }
}
