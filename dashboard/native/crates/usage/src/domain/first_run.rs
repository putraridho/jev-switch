//! The first-run screen: shown once, before the first overview, with one row per provider
//! saying where it stands and what to do next, then Start at login and Continue.

use jev_usage_core::ipc::{ProviderKey, Settings, Setup, Snapshot, Unavailable, UsageView};

use super::copy;

/// The heading.
pub const TITLE: &str = "Usage, in one place.";
/// The line under it.
pub const LEAD: &str = "Claude and Codex appear automatically when they're set up.";
/// The rows' heading.
pub const PROVIDERS: &str = "Providers";
/// The switch's label.
pub const START_AT_LOGIN: &str = "Start at login";
/// The button that closes the screen.
pub const CONTINUE: &str = "Continue";

/// Said when Start at login could not be saved.
pub const AUTOSTART_REFUSED: &str = "Couldn't change the start at login setting.";
/// Said when passing the screen could not be saved.
pub const CONTINUE_REFUSED: &str = "Couldn't save that. Press Continue to try again.";

/// The switch's hint; a compact window says it in fewer words.
pub fn start_at_login_hint(compact: bool) -> &'static str {
    if compact {
        "Flashboard waits in the tray."
    } else {
        "Flashboard starts with your session and waits in the tray."
    }
}

/// Where a provider stands, drawn as the row's mark.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Standing {
    /// A reading was found (a check).
    Found,
    /// Still asking (dots).
    Checking,
    /// Not set up yet, or no source (a dash).
    NotSetUp,
    /// Set up, but something is in the way (a warning).
    Problem,
}

/// One provider's row.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Row {
    /// Which.
    pub key: ProviderKey,
    /// "Claude".
    pub name: &'static str,
    /// Its mark.
    pub standing: Standing,
    /// Two or three words after the name: "not set up".
    pub status: &'static str,
    /// What to do next, in one sentence.
    pub next: String,
}

/// Whether the screen shows: the user has not passed it yet and the service has answered.
pub fn shown(snapshot: Option<&Snapshot>, settings: &Settings) -> bool {
    !settings.first_run_seen && snapshot.is_some()
}

/// What each provider shows once it works.
fn hint(provider: ProviderKey) -> &'static str {
    match provider {
        ProviderKey::Claude => "5-hour and 7-day windows.",
        ProviderKey::Codex => "5-hour and weekly windows.",
        ProviderKey::DeepSeek => "Balance.",
        ProviderKey::Antigravity => "Gemini and Claude/GPT limits.",
        ProviderKey::Grok => copy::NO_SOURCE[0],
    }
}

/// The rows, in the fixed provider order, without the providers the user hid.
pub fn rows(snapshot: &Snapshot) -> Vec<Row> {
    ProviderKey::ALL
        .into_iter()
        .filter_map(|key| snapshot.providers.iter().find(|p| p.provider == key && p.enabled))
        .map(|p| row(p.provider, &p.usage))
        .collect()
}

fn row(key: ProviderKey, usage: &UsageView) -> Row {
    let (standing, status, next) = match usage {
        UsageView::Known { .. } | UsageView::Stale { .. } => (Standing::Found, "found", hint(key).to_owned()),
        UsageView::Pending => (Standing::Checking, "checking", hint(key).to_owned()),
        UsageView::NotConfigured { setup: Setup::AddDeepSeekKey } => {
            (Standing::NotSetUp, "not set up", "Add a DEEPSEEK_API_KEY to see your balance.".to_owned())
        }
        UsageView::NotConfigured { setup: Setup::UseGateway } => {
            (Standing::NotSetUp, "not set up", "Run jev-claude once and it appears here.".to_owned())
        }
        UsageView::Unavailable { reason } => unavailable(key, *reason),
        UsageView::Unsupported => (Standing::NotSetUp, "no source yet", copy::NO_SOURCE[1].to_owned()),
    };
    Row { key, name: copy::name(key), standing, status, next }
}

fn unavailable(key: ProviderKey, reason: Unavailable) -> (Standing, &'static str, String) {
    let command = copy::login_command(key);
    let signed_out = matches!(reason, Unavailable::NotLoggedIn | Unavailable::Unauthorized);
    match (reason, command) {
        // Never signed in is simply not set up yet.
        (Unavailable::NotLoggedIn, Some(command)) => (Standing::NotSetUp, "not set up", format!("Sign in with {command}.")),
        (_, Some(command)) if signed_out => (Standing::Problem, "not signed in", format!("Sign in with {command}.")),
        _ => {
            let status = match reason {
                Unavailable::NotInstalled => "not installed",
                _ if signed_out => "not signed in",
                _ => "can't reach it yet",
            };
            (Standing::Problem, status, copy::unavailable(reason, key).text)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::overview::tests::provider;

    fn snapshot(providers: Vec<jev_usage_core::ipc::ProviderView>) -> Snapshot {
        Snapshot { generated_at: 1, providers, headline: None }
    }

    #[test]
    fn each_provider_says_where_it_stands_and_what_to_do() {
        let s = snapshot(vec![
            provider(ProviderKey::Grok, UsageView::Unsupported),
            provider(ProviderKey::Claude, UsageView::NotConfigured { setup: Setup::UseGateway }),
            provider(ProviderKey::Codex, UsageView::Unavailable { reason: Unavailable::NotLoggedIn }),
            provider(ProviderKey::DeepSeek, UsageView::NotConfigured { setup: Setup::AddDeepSeekKey }),
            provider(ProviderKey::Antigravity, UsageView::Pending),
        ]);
        let rows = rows(&s);
        let names: Vec<_> = rows.iter().map(|r| r.name).collect();
        assert_eq!(names, ["Claude", "Codex", "DeepSeek", "Antigravity", "Grok"]);
        assert_eq!(rows[1].next, "Sign in with codex login.");
        assert_eq!((rows[3].standing, rows[3].status), (Standing::Checking, "checking"));
        assert_eq!(rows[4].status, "no source yet");
    }

    #[test]
    fn a_hidden_provider_has_no_row_and_a_problem_names_itself() {
        let mut hidden = provider(ProviderKey::Grok, UsageView::Unsupported);
        hidden.enabled = false;
        let s = snapshot(vec![hidden, provider(ProviderKey::Claude, UsageView::Unavailable { reason: Unavailable::Offline })]);
        let rows = rows(&s);
        assert_eq!(rows.len(), 1);
        assert_eq!((rows[0].standing, rows[0].status), (Standing::Problem, "can't reach it yet"));
        assert_eq!(rows[0].next, "Can't reach Claude. Check your connection.");
    }

    #[test]
    fn it_shows_once_the_service_answers_until_passed() {
        let mut settings = Settings::defaults();
        assert!(!shown(None, &settings));
        assert!(shown(Some(&snapshot(Vec::new())), &settings));
        settings.first_run_seen = true;
        assert!(!shown(Some(&snapshot(Vec::new())), &settings));
    }
}
