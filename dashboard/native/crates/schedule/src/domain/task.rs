//! A scheduled task: a prompt, when it runs, where, and how much it may do unattended.

use chrono::{NaiveDate, NaiveDateTime};

use super::when::When;

/// A task's lasting identity.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct TaskId(pub u64);

/// How much a run may do with nobody watching: the composer's modes, in the sheet's order.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum May {
    /// Answers only; every edit and command asks, so the run waits for you.
    Ask,
    /// Reads and plans; changes nothing.
    Plan,
    /// Edits apply; a command that asks waits for you.
    #[default]
    Edit,
    /// Edits apply and commands run.
    Auto,
}

impl May {
    /// The four, in the sheet's order.
    pub const ALL: [Self; 4] = [Self::Ask, Self::Plan, Self::Edit, Self::Auto];

    /// Its label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Ask => "Ask",
            Self::Plan => "Plan",
            Self::Edit => "Edit",
            Self::Auto => "Auto",
        }
    }

    /// What it lets a run do, in the detail's May row.
    pub fn words(self) -> &'static str {
        match self {
            Self::Ask => "Ask: every edit and command waits for you",
            Self::Plan => "Plan: reads and plans, changes nothing",
            Self::Edit => "Edit: edits apply, commands ask",
            Self::Auto => "Auto: edits and commands run without asking",
        }
    }
}

/// When a run tells you about itself.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TellYou {
    /// Only when a run waits for you or fails.
    #[default]
    NeedsMeOrFails,
    /// After every run.
    EveryRun,
    /// Never: you look on the page.
    Never,
}

impl TellYou {
    /// The three, in the sheet's order.
    pub const ALL: [Self; 3] = [Self::NeedsMeOrFails, Self::EveryRun, Self::Never];

    /// Its label in the sheet.
    pub fn label(self) -> &'static str {
        match self {
            Self::NeedsMeOrFails => "When it needs me or fails",
            Self::EveryRun => "After every run",
            Self::Never => "Never",
        }
    }

    /// The detail's Tells you row.
    pub fn words(self) -> &'static str {
        match self {
            Self::NeedsMeOrFails => "When a run needs you or fails",
            Self::EveryRun => "After every run",
            Self::Never => "Never",
        }
    }
}

/// A scheduled task. The scheduler (the aggregate's root) is the only one that moves its
/// `last_due` and pauses it for a missing folder.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Task {
    /// Its identity.
    pub id: TaskId,
    /// Its name ("Nightly dependency bump").
    pub name: String,
    /// What each run is asked.
    pub prompt: String,
    /// When it runs.
    pub when: When,
    /// The folder it works in, as written ("~/src/jev-switch").
    pub folder: String,
    /// What a run may do.
    pub may: May,
    /// When it tells you.
    pub tell: TellYou,
    /// Whether a run missed while Flashboard was closed runs once when it opens.
    pub catch_up: bool,
    /// Paused: no run starts.
    pub paused: bool,
    /// When it was made (an interval counts from here until its first run).
    pub created: NaiveDateTime,
    /// The due time of the last run started or skipped; `None` before the first.
    pub last_due: Option<NaiveDateTime>,
}

impl Task {
    /// The time the next due time is counted from.
    pub fn counted_from(&self) -> NaiveDateTime {
        self.last_due.unwrap_or(self.created)
    }

    /// The next due time, or `None` while paused (or for a schedule that never fires).
    pub fn next_due(&self) -> Option<NaiveDateTime> {
        (!self.paused).then(|| self.when.next(self.counted_from())).flatten()
    }

    /// The folder's last part ("jev-switch"), for the list's line.
    pub fn folder_name(&self) -> &str {
        self.folder.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(&self.folder)
    }
}

/// What the new-task sheet hands over: a task without its identity or history.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Draft {
    /// The name.
    pub name: String,
    /// The prompt.
    pub prompt: String,
    /// When.
    pub when: When,
    /// Where.
    pub folder: String,
    /// What it may do.
    pub may: May,
    /// When it tells you.
    pub tell: TellYou,
    /// Whether a missed run runs once on opening.
    pub catch_up: bool,
}

/// Why the sheet can't schedule its draft yet; nothing is saved.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DraftError {
    /// The prompt is empty.
    NoPrompt,
    /// No folder was picked.
    NoFolder,
}

impl DraftError {
    /// The words under the field.
    pub fn words(&self) -> &'static str {
        match self {
            Self::NoPrompt => "Write what each run should do.",
            Self::NoFolder => "Pick the folder it works in.",
        }
    }
}

impl Draft {
    /// The task this draft makes, as `id`, made at `now`. A blank name takes the prompt's
    /// first words.
    pub fn into_task(self, id: TaskId, now: NaiveDateTime) -> Result<Task, DraftError> {
        let prompt = self.prompt.trim().to_owned();
        if prompt.is_empty() {
            return Err(DraftError::NoPrompt);
        }
        if self.folder.trim().is_empty() {
            return Err(DraftError::NoFolder);
        }
        let name = match self.name.trim() {
            "" => name_from(&prompt),
            name => name.to_owned(),
        };
        Ok(Task { id, name, prompt, when: self.when, folder: self.folder.trim().to_owned(), may: self.may, tell: self.tell, catch_up: self.catch_up, paused: false, created: now, last_due: None })
    }
}

/// The first five words of `prompt`, without a trailing stop.
fn name_from(prompt: &str) -> String {
    let words: Vec<&str> = prompt.split_whitespace().take(5).collect();
    words.join(" ").trim_end_matches(['.', ',', ':', ';']).to_owned()
}

/// The type every run's branch is named with: a scheduled run is routine upkeep.
pub const RUN_BRANCH_TYPE: &str = "chore";

/// The branch a run of task `name` on `day` works on, `<type>/<short-kebab-description>`:
/// `chore/nightly-dependency-bump-2026-12-11`. A second run the same day adds `-2`, `-3` …
/// while `taken` says the name exists.
pub fn run_branch(name: &str, day: NaiveDate, taken: impl Fn(&str) -> bool) -> String {
    let slug = changes::domain::worktree::branch_name("", name, |_| false);
    let first = format!("{RUN_BRANCH_TYPE}/{slug}-{}", day.format("%Y-%m-%d"));
    if !taken(&first) {
        return first;
    }
    (2..).map(|n| format!("{first}-{n}")).find(|branch| !taken(branch)).unwrap_or(first)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::when::At;

    fn draft() -> Draft {
        Draft { name: String::new(), prompt: "  Run cargo audit and pnpm audit. Then stop.".to_owned(), when: When::Daily(At::new(3, 0).unwrap()), folder: "~/src/jev-switch/".to_owned(), may: May::Auto, tell: TellYou::default(), catch_up: true }
    }

    #[test]
    fn a_draft_becomes_a_task() {
        let now = NaiveDateTime::parse_from_str("2026-12-11 09:40", "%Y-%m-%d %H:%M").unwrap();
        let task = draft().into_task(TaskId(5), now).unwrap();
        assert_eq!(task.name, "Run cargo audit and pnpm");
        assert_eq!(task.prompt, "Run cargo audit and pnpm audit. Then stop.");
        assert_eq!(task.folder_name(), "jev-switch");
        assert_eq!(task.next_due().unwrap().to_string(), "2026-12-12 03:00:00");
        assert_eq!(Draft { prompt: " ".into(), ..draft() }.into_task(TaskId(1), now), Err(DraftError::NoPrompt));
        assert_eq!(Draft { folder: "".into(), ..draft() }.into_task(TaskId(1), now), Err(DraftError::NoFolder));
    }

    #[test]
    fn a_paused_task_has_no_next_run() {
        let now = NaiveDateTime::parse_from_str("2026-12-11 09:40", "%Y-%m-%d %H:%M").unwrap();
        let mut task = draft().into_task(TaskId(5), now).unwrap();
        task.paused = true;
        assert_eq!(task.next_due(), None);
    }

    #[test]
    fn a_run_branch_says_what_it_is_and_which_day() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 11).unwrap();
        assert_eq!(run_branch("Nightly dependency bump", day, |_| false), "chore/nightly-dependency-bump-2026-12-11");
        let taken = |name: &str| name == "chore/morning-triage-2026-12-11";
        assert_eq!(run_branch("Morning triage", day, taken), "chore/morning-triage-2026-12-11-2");
    }
}
