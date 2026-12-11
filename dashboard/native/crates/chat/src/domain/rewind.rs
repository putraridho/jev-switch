//! Rewind, undo and fork: going back to just before one of your messages. Rewind does it in
//! this session; fork does it in a new one and leaves this one as it is; undo puts back only
//! the last turn's file edits and keeps the conversation. Pure: what would happen, in the
//! words the bar and the notes say, and why an adapter refuses.

use std::fmt;

/// A file you changed since the turn, which a rewind keeps as you left it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Kept {
    /// The file.
    pub path: String,
    /// When you changed it ("3:09 PM").
    pub at: String,
}

/// A turn running now, which rewinding stops first.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Running {
    /// The provider working ("Codex").
    pub provider: String,
    /// The turn's number.
    pub turn: usize,
}

/// What rewinding to just before a turn would do: the preview the rewind bar shows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Plan {
    /// The turn rewound to, counted from 1: the chat goes back to just before it.
    pub turn: usize,
    /// The last turn's number.
    pub last: usize,
    /// When the files go back to ("2:38 PM").
    pub at: String,
    /// The files that go back.
    pub files: Vec<String>,
    /// Files you changed since: kept, named.
    pub kept: Vec<Kept>,
    /// A turn still running.
    pub running: Option<Running>,
    /// A later turn that made a commit (its number).
    pub committed: Option<usize>,
}

fn files(n: usize) -> String {
    format!("{n} file{}", if n == 1 { "" } else { "s" })
}

impl Plan {
    /// "to before turn 4".
    pub fn heading(&self) -> String {
        format!("to before turn {}", self.turn)
    }

    /// How many files go back (the ones you changed since stay).
    pub fn going_back(&self) -> Vec<&str> {
        self.files.iter().map(String::as_str).filter(|file| !self.kept.iter().any(|kept| kept.path == *file)).collect()
    }

    /// "Turns 4 to 8 leave the chat, and 4 files go back to how they were at 2:38 PM:".
    pub fn leaves(&self) -> String {
        let turns = if self.turn >= self.last { format!("Turn {} leaves", self.last) } else { format!("Turns {} to {} leave", self.turn, self.last) };
        match self.going_back().len() {
            0 => format!("{turns} the chat, and no file changes."),
            n => format!("{turns} the chat, and {} {} back to how {} were at {}:", files(n), if n == 1 { "goes" } else { "go" }, if n == 1 { "it" } else { "they" }, self.at),
        }
    }

    /// The line after the files for the case that needs one: a file you changed, a turn running,
    /// a later commit, in that order of importance.
    pub fn caution(&self) -> Option<String> {
        if let Some(kept) = self.kept.first() {
            let others = self.going_back().len();
            return Some(format!("You changed {} yourself at {}. It stays as you left it; the other {} {} back.", kept.path, kept.at, files(others), if others == 1 { "goes" } else { "go" }));
        }
        if let Some(running) = &self.running {
            return Some(format!("{} is still working on turn {}. Rewinding stops it first.", running.provider, running.turn));
        }
        self.committed.map(|turn| format!("Turn {turn} made a commit. Rewind never changes commits: the files go back as uncommitted changes, and the commit stays."))
    }

    /// What happens to your message.
    pub fn comes_back(&self) -> String {
        format!("Your turn {} message comes back in the box. Until you send, Restore brings everything back.", self.turn)
    }

    /// The bar's main button.
    pub fn button(&self) -> String {
        if self.running.is_some() {
            "Stop and rewind".to_owned()
        } else if let (Some(_), n @ 1..) = (self.kept.first(), self.going_back().len()) {
            format!("Rewind the other {n}")
        } else {
            "Rewind".to_owned()
        }
    }
}

/// What a rewind left: the dashed row where the turns were.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Rewound {
    /// How many turns left.
    pub turns: usize,
    /// When ("3:12 PM").
    pub at: String,
    /// How many files went back.
    pub files: usize,
    /// Restore is still offered (until you send again).
    pub restorable: bool,
}

impl Rewound {
    /// "5 turns rewound" and the rest of the line, " at 3:12 PM · 4 files put back".
    pub fn words(&self) -> (String, String) {
        (format!("{} rewound", if self.turns == 1 { "1 turn".to_owned() } else { format!("{} turns", self.turns) }), format!(" at {} · {} put back", self.at, files(self.files)))
    }
}

/// What undo did to the last turn's edits.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Undone {
    /// When ("3:14 PM").
    pub at: String,
    /// The files put back.
    pub files: Vec<String>,
}

impl Undone {
    /// "You undid this turn's edits" and the rest, " at 3:14 PM." (the files follow in mono).
    pub fn words(&self) -> (&'static str, String) {
        ("You undid this turn's edits", format!(" at {}.", self.at))
    }

    /// The tail after the files: "are back as they were." / "is back as it was."
    pub fn tail(&self) -> &'static str {
        if self.files.len() == 1 {
            "is back as it was."
        } else {
            "are back as they were."
        }
    }
}

/// The note at the start of a forked session.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Forked {
    /// The session it came from.
    pub from: String,
    /// The turn it forked before (from 1), or the end of the session.
    pub before: Option<usize>,
    /// When the files are as of ("2:38 PM").
    pub at: String,
    /// It has a worktree of its own.
    pub own_worktree: bool,
}

impl Forked {
    /// "Forked from" then the session's name, then the rest.
    pub fn words(&self) -> (&'static str, String) {
        let place = match self.before {
            Some(turn) => format!(" before turn {turn}."),
            None => " after its last turn.".to_owned(),
        };
        let files = if self.own_worktree {
            format!(" Its own worktree starts from the files as they were at {}.", self.at)
        } else {
            " It shares the folder, as it is now.".to_owned()
        };
        ("Forked from ", format!("{place}{files}"))
    }
}

/// Why a rewind, undo or fork was not done. Nothing changed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RewindError {
    /// The service keeps no checkpoints of this session's files.
    NoCheckpoints(String),
    /// There is no such turn (or no turn to undo).
    NoSuchTurn,
    /// Git said no.
    Failed(String),
}

impl fmt::Display for RewindError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoCheckpoints(why) | Self::Failed(why) => f.write_str(why),
            Self::NoSuchTurn => f.write_str("There is no such turn."),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan() -> Plan {
        Plan {
            turn: 4,
            last: 8,
            at: "2:38 PM".into(),
            files: vec!["src/app.html".into(), "src/lib/theme.ts".into(), "src/screens/Settings.svelte".into(), "CHANGELOG.md".into()],
            kept: Vec::new(),
            running: None,
            committed: None,
        }
    }

    #[test]
    fn the_bar_says_what_leaves_and_what_goes_back() {
        let plan = plan();
        assert_eq!(plan.heading(), "to before turn 4");
        assert_eq!(plan.leaves(), "Turns 4 to 8 leave the chat, and 4 files go back to how they were at 2:38 PM:");
        assert_eq!(plan.button(), "Rewind");
        assert_eq!(plan.caution(), None);
        assert!(plan.comes_back().starts_with("Your turn 4 message comes back in the box."));
    }

    #[test]
    fn a_file_you_changed_is_kept_and_named() {
        let mut plan = plan();
        plan.kept.push(Kept { path: "CHANGELOG.md".into(), at: "3:09 PM".into() });
        assert_eq!(plan.leaves(), "Turns 4 to 8 leave the chat, and 3 files go back to how they were at 2:38 PM:");
        assert_eq!(plan.caution().as_deref(), Some("You changed CHANGELOG.md yourself at 3:09 PM. It stays as you left it; the other 3 files go back."));
        assert_eq!(plan.button(), "Rewind the other 3");
    }

    #[test]
    fn a_running_turn_is_stopped_first_and_a_commit_stays() {
        let mut plan = plan();
        plan.running = Some(Running { provider: "Codex".into(), turn: 8 });
        assert_eq!(plan.caution().as_deref(), Some("Codex is still working on turn 8. Rewinding stops it first."));
        assert_eq!(plan.button(), "Stop and rewind");
        plan.running = None;
        plan.committed = Some(7);
        assert!(plan.caution().is_some_and(|c| c.starts_with("Turn 7 made a commit.")));
    }

    #[test]
    fn the_last_turn_alone_and_no_files() {
        let mut plan = plan();
        plan.turn = 8;
        plan.files.clear();
        assert_eq!(plan.leaves(), "Turn 8 leaves the chat, and no file changes.");
    }

    #[test]
    fn the_notes_after_are_worded() {
        let rewound = Rewound { turns: 5, at: "3:12 PM".into(), files: 4, restorable: true };
        assert_eq!(rewound.words(), ("5 turns rewound".to_owned(), " at 3:12 PM · 4 files put back".to_owned()));
        let undone = Undone { at: "3:14 PM".into(), files: vec!["a".into(), "b".into()] };
        assert_eq!(undone.words().1, " at 3:14 PM.");
        assert_eq!(undone.tail(), "are back as they were.");
        let fork = Forked { from: "Dark-mode toggle".into(), before: Some(4), at: "2:38 PM".into(), own_worktree: true };
        assert_eq!(fork.words().1, " before turn 4. Its own worktree starts from the files as they were at 2:38 PM.");
    }
}
