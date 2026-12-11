//! Where each provider sits on the page. Every provider has one place, whatever its state,
//! so a failing or loading provider never makes the page reflow: every provider with plan
//! windows (Claude, Antigravity, Codex) is a plan meter at the top, the rest sit under "Other
//! providers", and providers with no usage source
//! share one quiet block at the end. Hidden providers have no place. Within a group the order
//! is the fixed provider order.

use jev_usage_core::ipc::{ProviderKey, ProviderView, Snapshot, StaleCause, Unavailable, UsageView, WindowKind};
use jev_usage_core::label::Label;

/// Where a provider sits.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Place {
    /// The plan meters at the top.
    Meters,
    /// Under "Other providers".
    Others,
}

/// Where `provider` sits: a property of the provider, never of its state. A provider whose plan
/// is read in windows is a plan meter, whoever makes it; balances and the rest are "Other".
pub fn place(provider: ProviderKey) -> Place {
    match provider {
        ProviderKey::Claude | ProviderKey::Antigravity | ProviderKey::Codex => Place::Meters,
        ProviderKey::DeepSeek | ProviderKey::Grok => Place::Others,
    }
}

/// The windows a plan-meter provider shows, drawn empty while there is no reading, so the
/// column keeps its size in every state. Antigravity's are its own Gemini windows, named as
/// its reading names them; its Claude/GPT windows join them once read.
pub fn expected_windows(provider: ProviderKey) -> Vec<WindowKind> {
    let named = |label: &str| Label::parse(label).map(|label| WindowKind::Named { label });
    match (place(provider), provider) {
        (Place::Meters, ProviderKey::Antigravity) => ["gemini_5h", "gemini_7d"].into_iter().filter_map(named).collect(),
        (Place::Meters, _) => vec![WindowKind::FiveHour, WindowKind::SevenDay],
        (Place::Others, _) => Vec::new(),
    }
}

/// The page's three groups, each in the fixed provider order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Arrangement<'a> {
    /// The providers read in plan windows.
    pub meters: Vec<&'a ProviderView>,
    /// Balances and the other usage sources.
    pub others: Vec<&'a ProviderView>,
    /// Providers Flashboard has no source for.
    pub unsupported: Vec<&'a ProviderView>,
}

impl Arrangement<'_> {
    /// Nothing to show at all: every provider is hidden.
    pub fn is_empty(&self) -> bool {
        self.meters.is_empty() && self.others.is_empty() && self.unsupported.is_empty()
    }
}

/// Splits the shown providers into their places.
pub fn arrange(snapshot: &Snapshot) -> Arrangement<'_> {
    let order = |item: &&ProviderView| ProviderKey::ALL.iter().position(|key| *key == item.provider);
    let mut shown: Vec<&ProviderView> = snapshot.providers.iter().filter(|item| item.enabled).collect();
    shown.sort_by_key(order);
    let mut arrangement = Arrangement::default();
    for item in shown {
        if matches!(item.usage, UsageView::Unsupported) {
            arrangement.unsupported.push(item);
        } else if place(item.provider) == Place::Meters {
            arrangement.meters.push(item);
        } else {
            arrangement.others.push(item);
        }
    }
    arrangement
}

/// Whether every provider Flashboard reads is failing because the computer is offline: then
/// one page-wide line says so instead of a line per provider. Providers with nothing to read
/// (no source, not set up, hidden) do not count.
pub fn all_offline(snapshot: &Snapshot) -> bool {
    let read: Vec<&ProviderView> = snapshot
        .providers
        .iter()
        .filter(|item| item.enabled && !matches!(item.usage, UsageView::Unsupported | UsageView::NotConfigured { .. }))
        .collect();
    !read.is_empty()
        && read.iter().all(|item| {
            matches!(
                item.usage,
                UsageView::Unavailable { reason: Unavailable::Offline }
                    | UsageView::Stale { cause: StaleCause::Failing { reason: Unavailable::Offline }, .. }
            )
        })
}

/// When the newest reading was taken (epoch milliseconds), if any provider has one.
pub fn newest_reading_at(snapshot: &Snapshot) -> Option<u64> {
    snapshot
        .providers
        .iter()
        .filter_map(|item| match &item.usage {
            UsageView::Known { reading } | UsageView::Stale { reading, .. } => Some(reading.observed_at),
            _ => None,
        })
        .max()
}

/// Whether any provider is being asked right now.
pub fn refreshing(snapshot: &Snapshot) -> bool {
    snapshot.providers.iter().any(|item| item.refresh.in_flight)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use jev_usage_core::ipc::{ReadingView, RefreshView, Setup};

    pub(crate) fn refresh() -> RefreshView {
        RefreshView {
            in_flight: false,
            last_attempt_at: None,
            next_at: None,
            free_refresh: true,
            live_check: false,
            live_check_error: None,
        }
    }

    pub(crate) fn provider(key: ProviderKey, usage: UsageView) -> ProviderView {
        ProviderView { provider: key, enabled: true, usage, refresh: refresh() }
    }

    fn snapshot(providers: Vec<ProviderView>) -> Snapshot {
        Snapshot { generated_at: 0, providers, headline: None }
    }

    #[test]
    fn every_provider_keeps_its_place_whatever_its_state() {
        let offline = UsageView::Unavailable { reason: Unavailable::Offline };
        let s = snapshot(vec![
            provider(ProviderKey::Grok, UsageView::Unsupported),
            provider(ProviderKey::DeepSeek, UsageView::NotConfigured { setup: Setup::AddDeepSeekKey }),
            provider(ProviderKey::Codex, offline),
            provider(ProviderKey::Antigravity, UsageView::Pending),
            provider(ProviderKey::Claude, UsageView::Pending),
        ]);
        let a = arrange(&s);
        let keys = |list: &[&ProviderView]| list.iter().map(|item| item.provider).collect::<Vec<_>>();
        assert_eq!(keys(&a.meters), [ProviderKey::Claude, ProviderKey::Codex, ProviderKey::Antigravity]);
        assert_eq!(keys(&a.others), [ProviderKey::DeepSeek]);
        assert_eq!(keys(&a.unsupported), [ProviderKey::Grok]);
    }

    #[test]
    fn antigravity_is_a_plan_meter_with_its_gemini_windows_drawn_while_unread() {
        assert_eq!(place(ProviderKey::Antigravity), Place::Meters);
        let names: Vec<String> = expected_windows(ProviderKey::Antigravity).iter().map(jev_usage_core::text::window_name).collect();
        assert_eq!(names, ["Gemini 5-hour", "Gemini 7-day"]);
    }

    #[test]
    fn hidden_providers_have_no_place() {
        let mut hidden = provider(ProviderKey::Claude, UsageView::Pending);
        hidden.enabled = false;
        assert!(arrange(&snapshot(vec![hidden])).is_empty());
    }

    #[test]
    fn offline_means_every_read_provider_is_offline() {
        let offline = || UsageView::Unavailable { reason: Unavailable::Offline };
        let mut s = snapshot(vec![
            provider(ProviderKey::Claude, offline()),
            provider(ProviderKey::Codex, offline()),
            provider(ProviderKey::Grok, UsageView::Unsupported),
        ]);
        assert!(all_offline(&s));
        s.providers.push(provider(ProviderKey::DeepSeek, UsageView::Pending));
        assert!(!all_offline(&s));
        assert!(!all_offline(&snapshot(vec![provider(ProviderKey::Grok, UsageView::Unsupported)])));
    }

    #[test]
    fn the_newest_reading_counts_stale_ones_too() {
        let reading = |at| ReadingView { observed_at: at, plan: None, meters: Vec::new() };
        let s = snapshot(vec![
            provider(ProviderKey::Claude, UsageView::Known { reading: reading(5) }),
            provider(
                ProviderKey::Codex,
                UsageView::Stale { reading: reading(9), since: 9, cause: StaleCause::Quiet },
            ),
        ]);
        assert_eq!(newest_reading_at(&s), Some(9));
    }
}
