//! Every sentence the side pane says, so the views only place them.

use super::pane::Tab;
use super::preview::{Verb, Width};

/// A tab's label.
pub fn tab(tab: Tab) -> &'static str {
    match tab {
        Tab::Preview => "Preview",
        Tab::Files => "Files",
    }
}

/// The button that hides the pane.
pub const HIDE: &str = "Hide";

/// The width switch's labels.
pub fn width(width: Width) -> &'static str {
    match width {
        Width::Fit => "Fit",
        Width::Desktop => "1280",
        Width::Phone => "390",
    }
}

/// A log row's verb.
pub fn verb(verb: Verb) -> &'static str {
    match verb {
        Verb::Open => "Open",
        Verb::Click => "Click",
        Verb::Type => "Type",
        Verb::Scroll => "Scroll",
        Verb::Shot => "Shot",
        Verb::Read => "Read",
    }
}

/// What an action did, in the past tense, for the driver strip: "Clicked “Dark” in Theme".
pub fn did(verb: Verb, what: &str) -> String {
    let done = match verb {
        Verb::Open => "Opened",
        Verb::Click => "Clicked",
        Verb::Type => "Typed into",
        Verb::Scroll => "Scrolled",
        Verb::Shot => "Took",
        Verb::Read => "Read",
    };
    format!("{done} {what}")
}

/// Your click in the log, where the page has no name for what was clicked: "the page at 412, 306".
pub fn at_point(x: u32, y: u32) -> String {
    format!("the page at {x}, {y}")
}

/// The driver strip while Claude uses the page.
pub const CLAUDE_USING: &str = "Claude is using the app";
/// What Claude is doing, after the strip's heading: "· Clicked Dark · step 4".
pub fn claude_step(doing: &str, step: usize) -> String {
    format!("· {doing} · step {step}")
}
/// The strip's button while Claude drives.
pub const TAKE_OVER: &str = "Take over";
/// How to take over, beside the button.
pub const CLICK_THE_PAGE: &str = "click the page";
/// The driver strip while you use the page.
pub const YOU_USING: &str = "You're using the app";
/// After it.
pub const CLAUDE_WAITS: &str = "· Claude waits for you";
/// The strip's button while you drive.
pub const HAND_BACK: &str = "Hand back";

/// The log's heading.
pub const WHAT_HAPPENED: &str = "What happened";
/// The console's counts: "Console · 0 errors · 14 requests".
pub fn console(errors: usize, requests: usize) -> String {
    let errors = plural(errors, "error", "errors");
    if requests == 0 {
        format!("Console · {errors}")
    } else {
        format!("Console · {errors} · {}", plural(requests, "request", "requests"))
    }
}
/// A row of yours in the log.
pub const BY_YOU: &str = "you";

/// The page with no server known.
pub const NOTHING_RUNNING: &str = "Nothing running yet";
/// What starting does, under it.
pub const NOTHING_RUNNING_NOTE: &str = "Start runs the dev command in a terminal tab of this session, so you can read and stop it there.";
/// The button that starts the dev command: "Start pnpm dev".
pub fn start(command: &str) -> String {
    format!("Start {command}")
}
/// No dev command was found.
pub const NO_COMMAND: &str = "No dev command found in package.json, Cargo.toml or a Procfile. Type an address above.";
/// The server is starting.
pub const STARTING: &str = "Starting…";
/// The server stopped: over the hatched last picture.
pub const STOPPED: &str = "Server stopped";
/// No browser could start.
pub const NO_BROWSER: &str = "No browser to draw the page with. Install Chrome, Chromium or Edge (or point FLASHBOARD_BROWSER at one), then open the page again.";

/// Claude asks to open a site off this machine: "Claude wants to open example.com".
pub fn asks_to_open(host: &str) -> String {
    format!("Claude wants to open {host}")
}
/// Why it asks.
pub const NOT_ON_THIS_MACHINE: &str = "It isn't on this machine.";
/// Allow it.
pub const OPEN: &str = "Open";
/// Refuse it.
pub const NOT_NOW: &str = "Not now";

/// The Go to file field.
pub const GO_TO_FILE: &str = "Go to file";
/// The heading over the session's changed files.
pub const CHANGED_IN_SESSION: &str = "Changed in this session";
/// Beside the tree's heading when the folder is a worktree.
pub const WORKTREE: &str = "worktree";
/// The editor with no file open.
pub const NO_FILE: &str = "Open a file from the tree, or Go to file.";
/// The folder could not be read.
pub fn folder_unreadable(why: &str) -> String {
    format!("Can't read the folder: {why}")
}

/// The floating action beside selected lines: "Add lines 14–15 to the message".
pub fn add_lines(first: usize, last: usize) -> String {
    if first == last {
        format!("Add line {first} to the message")
    } else {
        format!("Add lines {first}–{last} to the message")
    }
}
/// The editor's footer, unsaved lines: "1 unsaved line ·".
pub fn unsaved(lines: usize) -> String {
    format!("{} ·", plural(lines, "unsaved line", "unsaved lines"))
}
/// After the save key.
pub const SAVES: &str = "saves";
/// Claude's lines: "8 lines by Claude".
pub fn by_claude(lines: usize) -> String {
    format!("{} by Claude", plural(lines, "line", "lines"))
}
/// The caret: "Ln 15, Col 38".
pub fn position(line: usize, col: usize) -> String {
    format!("Ln {line}, Col {col}")
}
/// The locked banner's first words.
pub const CLAUDE_EDITING: &str = "Claude is editing this file.";
/// And the rest.
pub const READ_ONLY_UNTIL: &str = "Read-only until the turn ends.";
/// The locked editor's footer.
pub const READ_ONLY_WHILE: &str = "Read-only while Claude edits";
/// A tab Claude is writing.
pub const CLAUDE: &str = "Claude";
/// The conflict banner: "Claude changed Appearance.svelte while you were editing it."
pub fn claude_changed(name: &str) -> String {
    format!("Claude changed {name} while you were editing it.")
}
/// The conflict banner's second sentence.
pub fn kept(yours: usize, overlapped: bool) -> String {
    let lines = plural(yours, "unsaved line is", "unsaved lines are");
    if overlapped {
        format!("Your {lines} kept after Claude's.")
    } else {
        format!("Your {lines} kept.")
    }
}
/// Merge choices.
pub const KEEP_BOTH: &str = "Keep both";
/// Show Claude's file beside yours.
pub const COMPARE: &str = "Compare";
/// Back from comparing.
pub const BACK_TO_YOURS: &str = "Back to yours";
/// Drop your lines.
pub const TAKE_CLAUDES: &str = "Take Claude's";
/// The footer while comparing.
pub const CLAUDES_VERSION: &str = "Claude's version · read-only";
/// A file too big to edit.
pub const TOO_BIG: &str = "Over 2 MB or 20,000 lines · read-only";
/// A binary file: "48 KB · not a text file".
pub fn binary(bytes: u64) -> String {
    format!("{} · not a text file", size(bytes))
}
/// A picture, PDF or recording.
pub const MEDIA: &str = "Opens in the media preview.";
/// A program: the pane won't run it.
pub const PROGRAM: &str = "A program. Flashboard doesn't open programs; run it from the terminal if you mean to.";
/// The button for a file the editor can't show.
pub const OPEN_DEFAULT: &str = "Open in default app";
/// The file could not be written.
pub fn not_saved(why: &str) -> String {
    format!("Not saved: {why}")
}

/// A size in words: "48 KB", "2.1 MB".
pub fn size(bytes: u64) -> String {
    match bytes {
        b if b < 1024 => format!("{b} bytes"),
        b if b < 1024 * 1024 => format!("{} KB", (b + 512) / 1024),
        b => format!("{:.1} MB", b as f64 / (1024.0 * 1024.0)),
    }
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sentences_read_as_the_design_says() {
        assert_eq!(console(0, 14), "Console · 0 errors · 14 requests");
        assert_eq!(console(2, 0), "Console · 2 errors");
        assert_eq!(claude_step("Clicked Dark", 4), "· Clicked Dark · step 4");
        assert_eq!(add_lines(14, 15), "Add lines 14–15 to the message");
        assert_eq!(add_lines(3, 3), "Add line 3 to the message");
        assert_eq!(unsaved(1), "1 unsaved line ·");
        assert_eq!(by_claude(8), "8 lines by Claude");
        assert_eq!(position(15, 38), "Ln 15, Col 38");
        assert_eq!(kept(1, false), "Your 1 unsaved line is kept.");
        assert_eq!(start("pnpm dev"), "Start pnpm dev");
        assert_eq!(size(49_000), "48 KB");
        assert_eq!(size(2_202_010), "2.1 MB");
        assert_eq!(width(Width::Phone), "390");
        assert_eq!(verb(Verb::Shot), "Shot");
        assert_eq!(did(Verb::Click, "“Dark” in Theme"), "Clicked “Dark” in Theme");
        assert_eq!(at_point(412, 306), "the page at 412, 306");
    }
}
