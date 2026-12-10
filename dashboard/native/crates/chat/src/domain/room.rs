//! Room and footprint: how much room each provider has (the rail's providers, the welcome's
//! "are ready"), and what a session has changed and spent (the rail's last section).

use super::pick::CatalogProvider;
use super::transcript::Text;

/// One provider's room, as the rail lists it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProviderRoom {
    /// "Claude".
    pub name: Text,
    /// "Max 5x · 5-hour · 2h 10m", or why it can't be used ("Not signed in").
    pub line: Text,
    /// Percent used of its fullest window; `None` when it can't be used now.
    pub used: Option<u8>,
}

impl ProviderRoom {
    /// Signed in with room left: it can take a turn.
    pub fn ready(&self) -> bool {
        self.used.is_some_and(|used| used < 100)
    }
}

/// What a ready provider with no usage reading adds to its plan.
pub const NO_READING: &str = "no usage reading";

/// The row for a provider usage has no reading of (not set up there, or not reachable),
/// using what the chat service says of its CLI: ready, it can take a turn (with nothing to
/// fill in its bar); not ready, the service's reason; with no status at all, `unread` as
/// usage worded it.
pub fn without_reading(name: &str, status: Option<&CatalogProvider>, unread: &str) -> ProviderRoom {
    let Some(status) = status else {
        return ProviderRoom { name: name.into(), line: unread.into(), used: None };
    };
    if status.ready {
        let line = [status.plan.as_deref().unwrap_or("Ready"), NO_READING].join(" · ");
        return ProviderRoom { name: name.into(), line: line.into(), used: Some(0) };
    }
    let mut reason = status.detail.trim().to_owned();
    if let Some(first) = reason.get(..1) {
        reason = first.to_uppercase() + &reason[1..];
    }
    let line = if reason.is_empty() { unread.to_owned() } else { reason };
    ProviderRoom { name: name.into(), line: line.into(), used: None }
}

/// A provider's name in the medium strip's 56 px: up to seven letters, else six and a dot
/// ("Antigr.").
pub fn strip_name(name: &str) -> String {
    if name.chars().count() > 7 {
        let mut short: String = name.chars().take(6).collect();
        short.push('.');
        short
    } else {
        name.to_owned()
    }
}

/// The names of the providers that can take a turn, in order.
pub fn ready(providers: &[ProviderRoom]) -> Vec<&str> {
    providers.iter().filter(|p| p.ready()).map(|p| &*p.name).collect()
}

/// A file the session changed, with its line counts.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FileChange {
    /// Its path, short ("screens/Settings.svelte").
    pub path: Text,
    /// Lines added.
    pub added: u32,
    /// Lines removed.
    pub removed: u32,
}

/// What a session has changed and spent so far.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Footprint {
    /// The files changed, in the order first changed.
    pub changes: Vec<FileChange>,
    /// Tokens in.
    pub tokens_in: u64,
    /// Tokens out.
    pub tokens_out: u64,
}

impl Footprint {
    /// "4,212 in · 612 out so far".
    pub fn tokens_line(&self) -> String {
        format!("{} in · {} out so far", grouped(self.tokens_in), grouped(self.tokens_out))
    }
}

/// Thousands separated by commas (4212 → "4,212"): one rule, kept with the Changes counts.
pub use changes::domain::words::grouped;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ready_means_signed_in_with_room() {
        let row = |name: &str, used: Option<u8>| ProviderRoom { name: name.into(), line: "".into(), used };
        let rows = [row("Claude", Some(64)), row("Full", Some(100)), row("DeepSeek", None), row("Codex", Some(0))];
        assert_eq!(ready(&rows), ["Claude", "Codex"]);
    }

    #[test]
    fn a_provider_without_a_reading_follows_what_its_cli_says() {
        let status = |ready: bool, detail: &str, plan: Option<&str>| CatalogProvider {
            name: "Codex".into(),
            ready,
            detail: detail.into(),
            plan: plan.map(Into::into),
            models: Vec::new(),
        };
        let ready = without_reading("Codex", Some(&status(true, "ready", Some("Plus"))), "Not signed in");
        assert_eq!((&*ready.line, ready.used, ready.ready()), ("Plus · no usage reading", Some(0), true));
        assert_eq!(&*without_reading("Codex", Some(&status(true, "", None)), "x").line, "Ready · no usage reading");
        let not = without_reading("Codex", Some(&status(false, "no API key", None)), "Not signed in");
        assert_eq!((&*not.line, not.used), ("No API key", None));
        assert_eq!(&*without_reading("Codex", Some(&status(false, " ", None)), "Not signed in").line, "Not signed in");
        assert_eq!(&*without_reading("Codex", None, "Not signed in").line, "Not signed in");
    }

    #[test]
    fn strip_names_fit_56_px() {
        assert_eq!([strip_name("Claude"), strip_name("Antigravity"), strip_name("DeepSek")], ["Claude", "Antigr.", "DeepSek"]);
    }

    #[test]
    fn token_counts_are_grouped() {
        assert_eq!(Footprint { changes: Vec::new(), tokens_in: 4212, tokens_out: 612 }.tokens_line(), "4,212 in · 612 out so far");
        assert_eq!([grouped(0), grouped(999), grouped(1000), grouped(1_234_567)], ["0", "999", "1,000", "1,234,567"]);
    }
}
