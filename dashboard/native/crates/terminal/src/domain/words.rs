//! Every sentence the terminal panel says, so the view only places them.

/// The panel's heading.
pub const TITLE: &str = "Terminal";

/// What Esc does here, said while the panel has focus.
pub const ESC_GOES_TO_SHELL: &str = "Esc goes to the shell";

/// The button that hides the panel.
pub const HIDE: &str = "Hide";

/// The floating action that puts the selection into the message.
pub const ADD_TO_MESSAGE: &str = "Add to message";

/// The floating action that copies the selection.
pub const COPY: &str = "Copy";

/// "2 more ▾" on a narrow panel that shows one tab.
pub fn more_tabs(hidden: usize) -> String {
    format!("{hidden} more ▾")
}

/// The line of a tab whose process ended: "Process exited 0 at 3:31 PM · Enter runs pnpm dev again".
pub fn ended(code: i32, at: &str) -> String {
    format!("Process exited {code} at {at}")
}

/// What Enter does in an ended tab.
pub fn restart(command: &str) -> String {
    format!("runs {command} again")
}

/// A command Claude left running: "Claude started this in turn 5".
pub fn started_by(who: &str, turn: usize) -> String {
    format!("{who} started this in turn {turn}")
}

/// The panel's first line: the folder and the branch it opened in.
pub fn opened_in(folder: &str, branch: Option<&str>) -> (String, Option<String>) {
    (folder.to_owned(), branch.map(|branch| format!("on {branch}")))
}

/// The worktree the session used is gone: what to do about it.
pub fn folder_gone(removed: &str, instead: &str) -> (String, String) {
    (format!("The worktree {removed} was removed. Open a terminal in "), format!("{instead} instead?"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sentences_read_as_the_design_says() {
        assert_eq!(ended(0, "3:31 PM"), "Process exited 0 at 3:31 PM");
        assert_eq!(restart("pnpm dev"), "runs pnpm dev again");
        assert_eq!(started_by("Claude", 5), "Claude started this in turn 5");
        assert_eq!(more_tabs(2), "2 more ▾");
        assert_eq!(opened_in("~/src/jev-switch", Some("main")), ("~/src/jev-switch".to_owned(), Some("on main".to_owned())));
        assert_eq!(folder_gone("~/w", "~/src").0, "The worktree ~/w was removed. Open a terminal in ");
    }
}
