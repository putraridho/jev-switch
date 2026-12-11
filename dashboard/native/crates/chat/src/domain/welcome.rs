//! The welcome a new session opens on: the question, which providers are ready, and three
//! starting points for whatever project the session works in.

/// The welcome's title.
pub const TITLE: &str = "What should we work on?";

/// The starting points offered under it: true of any project, since the session's folder can
/// be anything. Pressing one puts it in the box ([`with_suggestion`]) to edit or send.
pub const SUGGESTIONS: [&str; 3] = ["Explain how this project is laid out", "Run the tests and fix what fails", "Find a bug and fix it"];

/// The box after a starting point is pressed: the suggestion in an empty box, or after what
/// is typed on a line of its own, so nothing typed is lost.
pub fn with_suggestion(typed: &str, suggestion: &str) -> String {
    let typed = typed.trim_end();
    if typed.is_empty() {
        suggestion.to_owned()
    } else {
        format!("{typed}\n{suggestion}")
    }
}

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
    fn the_starting_points_fit_any_project_and_go_into_the_box() {
        for words in ["router", "provider", "80%", "checks"] {
            assert!(SUGGESTIONS.iter().all(|s| !s.contains(words)), "{words} is about Flashboard, not the project");
        }
        assert_eq!(with_suggestion("", SUGGESTIONS[1]), "Run the tests and fix what fails");
        assert_eq!(with_suggestion("In src/ ", SUGGESTIONS[2]), "In src/\nFind a bug and fix it");
    }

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
