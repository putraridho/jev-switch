//! The rail's providers from the usage service's snapshot: how much of its fullest window
//! each has used, and a line about its plan and when the window resets.

use jev_usage_core::ipc::{MeterView, ProviderView, Snapshot, UsageView};
use jev_usage_core::text::{countdown, plan_name, provider_name, window_name, LocalTime};
use jev_usage_core::time::UnixSeconds;

use crate::domain::pick::Catalog;
use crate::domain::room::{without_reading, ProviderRoom};

/// What a provider that is not set up says.
pub const NOT_SIGNED_IN: &str = "Not signed in";

/// The windows of a reading and the percent of the fullest, with the soonest reset of it.
fn fullest(meters: &[MeterView]) -> Option<(u8, String, Option<u64>)> {
    meters
        .iter()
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
}
