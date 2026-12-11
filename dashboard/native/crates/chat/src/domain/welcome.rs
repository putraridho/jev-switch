//! The welcome a new session opens on: the question, which providers are ready, and three
//! starting points.

/// The welcome's title.
pub const TITLE: &str = "What should we work on?";

/// The starting points offered under it.
pub const SUGGESTIONS: [&str; 3] =
    ["Explain how the router picks a provider", "Add a test for the 80% warning mark", "Run the checks and fix what fails"];

/// "Each turn goes to whichever provider suits it and has room left. Claude, Codex and
/// Antigravity are ready." The second sentence names the providers that can take a turn now.
pub fn line(ready: &[&str]) -> String {
    const LEAD: &str = "Each turn goes to whichever provider suits it and has room left.";
    match ready {
        [] => format!("{LEAD} None is ready yet: sign in to one in Settings."),
        [one] => format!("{LEAD} {one} is ready."),
        [rest @ .., last] => format!("{LEAD} {} and {last} are ready.", rest.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_names_who_is_ready() {
        assert_eq!(
            line(&["Claude", "Codex", "Antigravity"]),
            "Each turn goes to whichever provider suits it and has room left. Claude, Codex and Antigravity are ready."
        );
        assert!(line(&["Claude"]).ends_with("Claude is ready."));
        assert!(line(&["Claude", "Codex"]).ends_with("Claude and Codex are ready."));
        assert!(line(&[]).ends_with("sign in to one in Settings."));
    }
}
