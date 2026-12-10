//! Room and footprint: how much room each provider has (the rail's providers, the welcome's
//! "are ready"), and what a session has changed and spent (the rail's last section).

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

/// `n` with thousands separated by commas: 4212 → "4,212".
pub fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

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
    fn strip_names_fit_56_px() {
        assert_eq!([strip_name("Claude"), strip_name("Antigravity"), strip_name("DeepSek")], ["Claude", "Antigr.", "DeepSek"]);
    }

    #[test]
    fn token_counts_are_grouped() {
        assert_eq!(Footprint { changes: Vec::new(), tokens_in: 4212, tokens_out: 612 }.tokens_line(), "4,212 in · 612 out so far");
        assert_eq!([grouped(0), grouped(999), grouped(1000), grouped(1_234_567)], ["0", "999", "1,000", "1,234,567"]);
    }
}
