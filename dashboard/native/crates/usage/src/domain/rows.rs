//! How a compact "Other providers" row words a provider's notice ("Usage · 320", "Usage states ·
//! compact"): the name stands just above the line, and only a failure the user has to act on
//! takes the alert colour. Pure.

use std::borrow::Cow;

use super::model::{Banner, Why};

/// The colour a row's line takes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RowTone {
    /// Quiet (a balance's caption, a notice Retry may clear, "Checking…").
    Muted,
    /// An old reading.
    Stale,
    /// A failure Retry can't fix: the user has to act ("didn't accept the saved credentials").
    Alert,
}

/// The tone of a row whose provider has `banner`.
pub fn tone(banner: &Banner) -> RowTone {
    match banner.why {
        Why::Stale => RowTone::Stale,
        Why::Unavailable if !banner.retry => RowTone::Alert,
        Why::Unavailable | Why::Setup => RowTone::Muted,
    }
}

/// The notice as a row under `name` says it: "No Antigravity usage to show…" reads "No usage
/// to show…", since the name is just above. Other sentences stay whole.
pub fn notice<'a>(text: &'a str, name: &str) -> Cow<'a, str> {
    match text.strip_prefix("No ").and_then(|rest| rest.strip_prefix(name)).and_then(|rest| rest.strip_prefix(' ')) {
        Some(rest) => Cow::Owned(format!("No {rest}")),
        None => Cow::Borrowed(text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::copy::Notice;

    fn banner(why: Why, retry: bool) -> Banner {
        Banner { notice: Notice { text: String::new(), command: None }, why, hide: false, retry }
    }

    #[test]
    fn only_a_failure_retry_cannot_fix_alarms() {
        assert_eq!(tone(&banner(Why::Unavailable, false)), RowTone::Alert);
        assert_eq!(tone(&banner(Why::Unavailable, true)), RowTone::Muted);
        assert_eq!(tone(&banner(Why::Stale, true)), RowTone::Stale);
        assert_eq!(tone(&banner(Why::Setup, false)), RowTone::Muted);
    }

    #[test]
    fn the_row_leaves_out_the_name_above_it() {
        let text = "No Antigravity usage to show. Use agy once, and check you're signed in.";
        assert_eq!(notice(text, "Antigravity"), "No usage to show. Use agy once, and check you're signed in.");
        assert_eq!(notice("DeepSeek didn't accept the saved credentials.", "DeepSeek"), "DeepSeek didn't accept the saved credentials.");
        assert_eq!(notice("No Antigravityish thing", "Antigravity"), "No Antigravityish thing");
    }
}
