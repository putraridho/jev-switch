//! The Providers page's rows: each provider's name, plan, what it shows, where it stands and
//! when it was read, from the usage service's snapshot.

use flashboard_usage::domain::copy::{self, Clock};
use jev_usage_core::ipc::{ProviderKey, ProviderView, Setup, Snapshot, StaleCause, Unavailable, UsageView};
use jev_usage_core::text;

use super::status::Health;

/// One provider's row.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Row {
    /// Which.
    pub key: ProviderKey,
    /// "Claude".
    pub name: &'static str,
    /// "Max 5x".
    pub plan: Option<String>,
    /// What it shows once it works.
    pub hint: &'static str,
    /// Where it stands.
    pub health: Health,
    /// "Connected".
    pub status: String,
    /// When it was read, or what to do ("Updated 1 min ago").
    pub when: String,
    /// `when` is a failure, said in the alert colour.
    pub alarming: bool,
    /// Shown on Usage.
    pub shown: bool,
    /// When its last good reading was taken (epoch ms).
    pub read_at: Option<u64>,
}

/// What each provider shows once it works.
pub fn hint(provider: ProviderKey) -> &'static str {
    match provider {
        ProviderKey::Claude => "5-hour and 7-day windows.",
        ProviderKey::Codex => "5-hour and weekly windows.",
        ProviderKey::DeepSeek => "Balance.",
        ProviderKey::Antigravity => "Gemini and Claude/GPT limits.",
        ProviderKey::Grok => copy::NO_SOURCE[0],
    }
}

/// The rows, in the fixed provider order, hidden ones included (their switch is off).
pub fn rows(snapshot: &Snapshot, hidden: &[ProviderKey], clock: &Clock<'_>) -> Vec<Row> {
    ProviderKey::ALL
        .into_iter()
        .filter_map(|key| snapshot.providers.iter().find(|p| p.provider == key))
        .map(|p| row(p, !hidden.contains(&p.provider), clock))
        .collect()
}

fn row(item: &ProviderView, shown: bool, clock: &Clock<'_>) -> Row {
    let key = item.provider;
    let read = |at: u64| copy::freshness(at, clock).0;
    let (health, status, when, alarming) = match &item.usage {
        UsageView::Known { reading } | UsageView::Stale { reading, cause: StaleCause::Quiet, .. } => {
            (Health::Ok, "Connected".to_owned(), read(reading.observed_at), false)
        }
        UsageView::Stale { reading, cause: StaleCause::Failing { reason }, .. } => (
            Health::Failed,
            "Couldn't read".to_owned(),
            format!("{} Last data {}", copy::unavailable(*reason, key).text, clock.age(reading.observed_at)),
            true,
        ),
        // A hidden provider is not read, so it would say "Checking…" for ever.
        UsageView::Pending if !shown => (Health::Off, "Off".to_owned(), "Not read while it is hidden".to_owned(), false),
        UsageView::Pending => (Health::Checking, "Checking…".to_owned(), String::new(), false),
        UsageView::NotConfigured { setup } => (Health::Off, "Not set up".to_owned(), setup_line(*setup), false),
        UsageView::Unsupported => {
            (Health::None, "No source".to_owned(), "Shows no number rather than a guess".to_owned(), false)
        }
        UsageView::Unavailable { reason } => unavailable(key, *reason),
    };
    Row {
        key,
        name: copy::name(key),
        read_at: match &item.usage {
            UsageView::Known { reading } | UsageView::Stale { reading, .. } => Some(reading.observed_at),
            _ => None,
        },
        plan: match &item.usage {
            UsageView::Known { reading } | UsageView::Stale { reading, .. } => {
                reading.plan.as_ref().map(|label| text::plan_name(label.as_str()))
            }
            _ => None,
        },
        hint: hint(key),
        health,
        status,
        when,
        alarming,
        shown,
    }
}

/// Where a provider's numbers come from, for Diagnostics.
pub fn source(provider: ProviderKey) -> &'static str {
    match provider {
        ProviderKey::Claude => "~/.claude/ local data",
        ProviderKey::Codex => "codex app-server",
        ProviderKey::DeepSeek => "DeepSeek balance API",
        ProviderKey::Antigravity => "agy",
        ProviderKey::Grok => "—",
    }
}

/// A source's status on Diagnostics: when it was last read, or why it wasn't
/// ("Read 1 min ago", "Signed out · last read 48 h ago", "No source to read").
pub fn source_status(row: &Row, clock: &Clock<'_>) -> String {
    let last = row.read_at.map(|at| copy::ago(at, clock).0);
    match (row.health, last) {
        (Health::Ok, Some(ago)) => format!("Read {ago}"),
        (Health::None, _) => "No source to read".to_owned(),
        (_, Some(ago)) => format!("{} · last read {ago}", row.status),
        (_, None) => row.status.clone(),
    }
}

fn setup_line(setup: Setup) -> String {
    match setup {
        Setup::UseGateway => "Run jev-claude once and it appears here.".to_owned(),
        Setup::AddDeepSeekKey => "Add a DEEPSEEK_API_KEY to see your balance.".to_owned(),
    }
}

fn unavailable(key: ProviderKey, reason: Unavailable) -> (Health, String, String, bool) {
    match reason {
        Unavailable::NotLoggedIn => (
            Health::NeedsYou,
            "Signed out".to_owned(),
            match copy::login_command(key) {
                Some(command) => format!("Sign in with {command}."),
                None => copy::unavailable(reason, key).text,
            },
            false,
        ),
        Unavailable::NotInstalled => {
            (Health::Missing, "Not installed".to_owned(), format!("{} isn't on your PATH", text::provider_name(key).to_lowercase()), false)
        }
        _ => (Health::Failed, "Couldn't read".to_owned(), copy::unavailable(reason, key).text, true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jev_usage_core::ipc::{ReadingView, RefreshView};
    use jev_usage_core::text::{LocalStamp, LocalTime};
    use jev_usage_core::time::{UnixMillis, UnixSeconds};

    struct Utc;
    impl LocalTime for Utc {
        fn local(&self, _: UnixSeconds) -> LocalStamp {
            LocalStamp { year: 2026, month: 12, day: 14, weekday: 0, hour: 14, minute: 16 }
        }
    }

    const NOW: u64 = 1_797_232_560_000;

    fn view(key: ProviderKey, usage: UsageView) -> ProviderView {
        let refresh = RefreshView {
            in_flight: false,
            last_attempt_at: None,
            next_at: None,
            free_refresh: true,
            live_check: false,
            live_check_error: None,
        };
        ProviderView { provider: key, enabled: true, usage, refresh }
    }

    #[test]
    fn each_state_says_where_the_provider_stands() {
        let clock = Clock { now: UnixMillis(NOW), local: &Utc, hour: jev_usage_core::ipc::HourCycle::H12 };
        let reading = ReadingView { observed_at: NOW - 60_000, plan: jev_usage_core::label::Label::parse("plus"), meters: Vec::new() };
        let snapshot = Snapshot {
            generated_at: NOW,
            providers: vec![
                view(ProviderKey::Grok, UsageView::Unsupported),
                view(ProviderKey::Codex, UsageView::Known { reading }),
                view(ProviderKey::DeepSeek, UsageView::Unavailable { reason: Unavailable::Unauthorized }),
                view(ProviderKey::Antigravity, UsageView::Unavailable { reason: Unavailable::NotLoggedIn }),
            ],
            headline: None,
        };
        let rows = rows(&snapshot, &[ProviderKey::Grok], &clock);
        let names: Vec<_> = rows.iter().map(|r| r.name).collect();
        assert_eq!(names, ["Codex", "DeepSeek", "Antigravity", "Grok"]);
        assert_eq!((rows[0].health, rows[0].when.as_str(), rows[0].plan.as_deref()), (Health::Ok, "Updated 1 min ago", Some("Plus")));
        assert!(rows[1].alarming && rows[1].health == Health::Failed);
        assert_eq!((rows[2].health, rows[2].status.as_str()), (Health::NeedsYou, "Signed out"));
        assert!(!rows[3].shown && rows[3].health == Health::None);
        let sources: Vec<_> = rows.iter().map(|r| source_status(r, &clock)).collect();
        assert_eq!(sources, ["Read 1 min ago", "Couldn't read", "Signed out", "No source to read"]);
    }

    #[test]
    fn a_hidden_provider_is_off_not_checking_for_ever() {
        let clock = Clock { now: UnixMillis(NOW), local: &Utc, hour: jev_usage_core::ipc::HourCycle::H12 };
        let snapshot = Snapshot {
            generated_at: NOW,
            providers: vec![view(ProviderKey::Claude, UsageView::Pending), view(ProviderKey::Codex, UsageView::Pending)],
            headline: None,
        };
        let rows = rows(&snapshot, &[ProviderKey::Codex], &clock);
        assert_eq!((rows[0].health, rows[0].status.as_str()), (Health::Checking, "Checking…"));
        assert_eq!((rows[1].health, rows[1].status.as_str(), rows[1].when.as_str()), (Health::Off, "Off", "Not read while it is hidden"));
    }
}
