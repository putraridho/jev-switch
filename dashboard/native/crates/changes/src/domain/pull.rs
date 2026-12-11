//! The pull request of a branch and its checks, as the Branch block reads them: what stage the
//! branch is in, the words for it, "Fix failing check" and its two tries, and the drafts of a
//! commit message and a pull request. GitHub's own formats are read by the adapter, never here.

use super::words;

/// How a check stands.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum CheckState {
    /// Finished well.
    Passed,
    /// Still running (or queued).
    Running,
    /// Finished badly.
    Failed,
}

/// One check of the pull request.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Check {
    /// Its name ("engine-tests").
    pub name: String,
    /// How it stands.
    pub state: CheckState,
    /// What it says about itself ("2 tests failed · 4m").
    pub note: String,
    /// Where its log is read.
    pub log: Option<String>,
}

/// Whether a pull request is still to merge.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrState {
    /// Open.
    Open,
    /// Merged into the base.
    Merged,
    /// Closed without merging.
    Closed,
}

/// What reviewers decided.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Review {
    /// Approved.
    Approved,
    /// Changes were asked for.
    ChangesRequested,
}

/// The pull request of the branch.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PullRequest {
    /// Its number.
    pub number: u32,
    /// Open, merged or closed.
    pub state: PrState,
    /// A draft.
    pub draft: bool,
    /// Its page.
    pub url: String,
    /// What reviewers decided, if they did.
    pub review: Option<Review>,
    /// Files that conflict with the base, when it can't merge cleanly.
    pub conflicts: Option<usize>,
    /// When it merged, as the block writes it ("2h ago").
    pub merged: Option<String>,
}

impl PullRequest {
    /// The word after the number: "Open", "Open · draft", "Approved", "Merged".
    pub fn status(&self) -> String {
        match (self.state, self.draft, self.review) {
            (PrState::Merged, ..) => "Merged".to_owned(),
            (PrState::Closed, ..) => "Closed".to_owned(),
            (_, true, _) => "Open · draft".to_owned(),
            (_, _, Some(Review::Approved)) => "Approved".to_owned(),
            (_, _, Some(Review::ChangesRequested)) => "Changes requested".to_owned(),
            _ => "Open".to_owned(),
        }
    }
}

/// A pull request with its checks.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Pull {
    /// The request.
    pub request: PullRequest,
    /// Its checks, as GitHub lists them.
    pub checks: Vec<Check>,
}

/// What the block knows about GitHub.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Standing {
    /// Not asked yet.
    Reading,
    /// There is no `gh` program.
    Missing,
    /// `gh` is not signed in on this computer.
    SignedOut,
    /// The branch has no GitHub remote to open a pull request on.
    NoRemote,
    /// Asked: the pull request of the branch, if it has one.
    Ready(Option<Pull>),
}

/// Where the branch stands with its pull request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Stage {
    /// No pull request yet.
    NoPr,
    /// Checks are running.
    Running,
    /// A check failed.
    Failing,
    /// The agent is fixing a failed check, in try `n`.
    Fixing(u8),
    /// Every check passed.
    Passed,
    /// The base has moved on and conflicts.
    Conflict,
    /// Merged.
    Merged,
}

/// How many times "Fix failing check" tries before it leaves the failure to the person.
pub const MAX_TRIES: u8 = 2;

/// "Fix failing check" at work: whether it acts by itself and how many tries it has used.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Fix {
    /// Fixes failing checks without being asked (off until the person turns it on).
    pub auto: bool,
    /// Tries used for the checks now failing.
    pub tries: u8,
    /// A try is running: the agent is changing files.
    pub active: bool,
}

impl Fix {
    /// Starts a try; the number of it. A try the person asked for always starts.
    pub fn begin(&mut self) -> u8 {
        self.tries = self.tries.saturating_add(1);
        self.active = true;
        self.tries
    }

    /// Stops the try that runs.
    pub fn stop(&mut self) {
        self.active = false;
    }

    /// Does the switch fix this failure by itself: it is on, no try runs and one is left.
    pub fn due(&self, pull: &Pull) -> bool {
        self.auto && !self.active && self.tries < MAX_TRIES && pull.first_failed().is_some() && pull.request.state == PrState::Open
    }

    /// Checks no longer fail: the tries start over.
    pub fn settled(&mut self, pull: &Pull) {
        if pull.first_failed().is_none() {
            self.tries = 0;
            self.active = false;
        }
    }
}

impl Pull {
    /// The first failed check.
    pub fn first_failed(&self) -> Option<&Check> {
        self.checks.iter().find(|check| check.state == CheckState::Failed)
    }

    /// How many checks are in `state`.
    pub fn count(&self, state: CheckState) -> usize {
        self.checks.iter().filter(|check| check.state == state).count()
    }

    /// The checks as a dot each, passed first, then running, then failed.
    pub fn dots(&self) -> Vec<CheckState> {
        let mut dots: Vec<CheckState> = self.checks.iter().map(|check| check.state).collect();
        dots.sort_by_key(|state| match state {
            CheckState::Passed => 0,
            CheckState::Running => 1,
            CheckState::Failed => 2,
        });
        dots
    }

    /// The stage, given what the agent is doing about a failure.
    pub fn stage(&self, fix: &Fix) -> Stage {
        if self.request.state == PrState::Merged {
            Stage::Merged
        } else if self.request.conflicts.is_some() {
            Stage::Conflict
        } else if fix.active && self.first_failed().is_some() {
            Stage::Fixing(fix.tries.clamp(1, MAX_TRIES))
        } else if self.first_failed().is_some() {
            Stage::Failing
        } else if self.count(CheckState::Running) > 0 {
            Stage::Running
        } else {
            Stage::Passed
        }
    }

    /// The summary beside the dots: "7 passed · 1 running · 1 failed", or "9 passed".
    pub fn summary(&self) -> Vec<(String, CheckState)> {
        [CheckState::Passed, CheckState::Running, CheckState::Failed]
            .into_iter()
            .filter_map(|state| {
                let n = self.count(state);
                let word = match state {
                    CheckState::Passed => "passed",
                    CheckState::Running => "running",
                    CheckState::Failed => "failed",
                };
                (n > 0).then(|| (format!("{n} {word}"), state))
            })
            .collect()
    }

    /// "Checks running · 4 of 9", while any run.
    pub fn running_line(&self) -> String {
        let done = self.checks.len() - self.count(CheckState::Running);
        format!("Checks running · {done} of {}", self.checks.len())
    }
}

/// The failing check's line: "2 tests failed · 4m" is its own note.
pub fn fixing_line(name: &str, tries: u8) -> String {
    format!("Fixing {name} · try {tries} of {MAX_TRIES}")
}

/// "sends 3.1k": how much of the log goes to the agent, from its length in characters (four
/// to a token until a turn measures the provider's rate).
pub fn sends(chars: usize) -> String {
    format!("sends {}", tokens(chars.div_ceil(4)))
}

/// `3100` tokens as "3.1k"; under a thousand as they are.
pub fn tokens(n: usize) -> String {
    if n < 1000 {
        n.to_string()
    } else {
        format!("{:.1}k", n as f64 / 1000.0)
    }
}

/// The message "Fix failing check" sends: what failed and only the failing output.
pub fn fix_message(check: &Check, output: &str) -> String {
    format!("The check {} failed on the pull request ({}). Fix it. This is only the failing output:\n\n{}", check.name, check.note, output.trim_end())
}

/// The words of the signed-out hatch.
pub const SIGNED_OUT: &str = "PR and checks need GitHub. gh isn't signed in on this computer.";

/// The hatch when there is no `gh` program.
pub const GH_MISSING: &str = "PR and checks need GitHub. The gh program isn't installed on this computer.";

/// The hatch when the branch's remote is not on GitHub.
pub const NO_REMOTE: &str = "PR and checks need a GitHub remote. This branch has none.";

/// "Merge PR #48 into main?".
pub fn merge_title(number: u32, base: &str) -> String {
    format!("Merge PR #{number} into {base}?")
}

/// What merging does, in the dialog.
pub fn merge_body(number: u32, branch: &str, base: &str) -> String {
    format!("{branch} is merged into {base} with a merge commit on GitHub. PR #{number} closes and its checks have passed. This cannot be undone from here.")
}

/// A file the commit card lists.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommitFile {
    /// Its path.
    pub path: String,
    /// Staged (else not staged or new).
    pub staged: bool,
    /// Lines added.
    pub added: u32,
    /// Lines removed.
    pub removed: u32,
    /// Ticked: goes into the commit.
    pub ticked: bool,
}

/// A drafted commit message and who drafted it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommitDraft {
    /// The first line.
    pub subject: String,
    /// The rest.
    pub body: String,
    /// The model that drafted it and what it cost in tokens; `None` when the words come from
    /// the file names alone.
    pub by: Option<(String, usize)>,
}

impl CommitDraft {
    /// The text the card's box starts with: subject, a blank line, the body.
    pub fn text(&self) -> String {
        if self.body.is_empty() {
            self.subject.clone()
        } else {
            format!("{}\n\n{}", self.subject, self.body)
        }
    }

    /// The caption under the card.
    pub fn caption(&self) -> String {
        match &self.by {
            Some((model, tokens_used)) => format!("Message drafted from the diff by {model}, {} tokens.", tokens(*tokens_used)),
            None => "Message drafted from the file names.".to_owned(),
        }
    }
}

/// A draft from the names of the files alone: "Update Settings.svelte" or "Update Settings.svelte
/// and 2 more files". The adapter that can ask a model does better; this one needs nothing.
pub fn draft_from_files(files: &[CommitFile]) -> CommitDraft {
    let name = |file: &CommitFile| file.path.rsplit('/').next().unwrap_or(&file.path).to_owned();
    let ticked: Vec<&CommitFile> = files.iter().filter(|file| file.ticked).collect();
    let subject = match ticked.as_slice() {
        [] => "Update files".to_owned(),
        [one] => format!("Update {}", name(one)),
        [first, rest @ ..] => format!("Update {} and {} more file{}", name(first), rest.len(), if rest.len() == 1 { "" } else { "s" }),
    };
    CommitDraft { subject, body: String::new(), by: None }
}

/// The card's title: "Commit 2 files".
pub fn commit_title(files: usize) -> String {
    words::files(files)
}

/// A drafted pull request.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PrDraft {
    /// The base branch.
    pub base: String,
    /// The branch.
    pub head: String,
    /// Its title.
    pub title: String,
    /// Its description.
    pub body: String,
    /// How many commits it carries.
    pub commits: usize,
    /// How many files it changes.
    pub files: usize,
}

/// A pull request drafted from the branch's commit titles, oldest first: the only title is the
/// title, or the branch's name in words; the body lists the commits.
pub fn draft_pull_request(base: &str, head: &str, titles: &[String], files: usize) -> PrDraft {
    let title = match titles {
        [one] => one.clone(),
        _ => {
            let last = head.rsplit('/').next().unwrap_or(head).replace(['-', '_'], " ");
            let mut chars = last.chars();
            chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
        }
    };
    let body = titles.iter().map(|title| format!("- {title}")).collect::<Vec<_>>().join("\n");
    PrDraft { base: base.to_owned(), head: head.to_owned(), title, body, commits: titles.len(), files }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(name: &str, state: CheckState) -> Check {
        Check { name: name.into(), state, note: "2 tests failed · 4m".into(), log: None }
    }

    fn request() -> PullRequest {
        PullRequest { number: 48, state: PrState::Open, draft: false, url: "https://github.com/a/b/pull/48".into(), review: None, conflicts: None, merged: None }
    }

    fn failing() -> Pull {
        let mut checks: Vec<Check> = (0..7).map(|i| check(&format!("c{i}"), CheckState::Passed)).collect();
        checks.push(check("lint", CheckState::Running));
        checks.push(check("engine-tests", CheckState::Failed));
        Pull { request: request(), checks }
    }

    #[test]
    fn a_failing_pull_reads_as_the_design_says() {
        let pull = failing();
        assert_eq!(pull.stage(&Fix::default()), Stage::Failing);
        assert_eq!(pull.summary().iter().map(|(text, _)| text.as_str()).collect::<Vec<_>>(), ["7 passed", "1 running", "1 failed"]);
        assert_eq!(pull.dots().last(), Some(&CheckState::Failed));
        assert_eq!(pull.first_failed().map(|c| c.name.as_str()), Some("engine-tests"));
        assert_eq!(pull.request.status(), "Open");
    }

    #[test]
    fn the_stage_follows_the_checks_the_fix_and_the_request() {
        let mut pull = failing();
        let mut fix = Fix::default();
        assert_eq!(fix.begin(), 1);
        assert_eq!(pull.stage(&fix), Stage::Fixing(1));
        pull.checks.retain(|c| c.state != CheckState::Failed);
        assert_eq!(pull.stage(&Fix::default()), Stage::Running);
        assert_eq!(pull.running_line(), "Checks running · 7 of 8");
        pull.checks.retain(|c| c.state == CheckState::Passed);
        assert_eq!(pull.stage(&Fix::default()), Stage::Passed);
        pull.request.conflicts = Some(2);
        assert_eq!(pull.stage(&Fix::default()), Stage::Conflict);
        pull.request.state = PrState::Merged;
        assert_eq!(pull.stage(&Fix::default()), Stage::Merged);
        assert_eq!(pull.request.status(), "Merged");
    }

    #[test]
    fn the_switch_fixes_by_itself_twice_and_only_when_on() {
        let pull = failing();
        let mut fix = Fix::default();
        assert!(!fix.due(&pull));
        fix.auto = true;
        assert!(fix.due(&pull));
        fix.begin();
        assert!(!fix.due(&pull), "a try runs");
        fix.stop();
        assert!(fix.due(&pull));
        fix.begin();
        fix.stop();
        assert!(!fix.due(&pull), "two tries are used");
        let mut passed = pull.clone();
        passed.checks.retain(|c| c.state == CheckState::Passed);
        fix.settled(&passed);
        assert_eq!(fix.tries, 0);
    }

    #[test]
    fn the_cost_is_said_in_tokens() {
        assert_eq!(sends(12_400), "sends 3.1k");
        assert_eq!(sends(100), "sends 25");
        assert_eq!(tokens(600), "600");
    }

    #[test]
    fn statuses_are_words() {
        let mut request = request();
        request.draft = true;
        assert_eq!(request.status(), "Open · draft");
        request.draft = false;
        request.review = Some(Review::Approved);
        assert_eq!(request.status(), "Approved");
        assert_eq!(fixing_line("engine-tests", 1), "Fixing engine-tests · try 1 of 2");
        assert_eq!(merge_title(48, "main"), "Merge PR #48 into main?");
    }

    #[test]
    fn drafts_come_from_the_files_and_the_commits() {
        let file = |path: &str, ticked| CommitFile { path: path.into(), staged: true, added: 1, removed: 0, ticked };
        assert_eq!(draft_from_files(&[file("src/a.rs", true)]).subject, "Update a.rs");
        assert_eq!(draft_from_files(&[file("src/a.rs", true), file("b.rs", true), file("c.rs", false)]).subject, "Update a.rs and 1 more file");
        assert_eq!(draft_from_files(&[]).subject, "Update files");
        let one = draft_pull_request("main", "claude/dark-mode-toggle", &["Add a toggle".into()], 2);
        assert_eq!((one.title.as_str(), one.body.as_str()), ("Add a toggle", "- Add a toggle"));
        let many = draft_pull_request("main", "claude/dark-mode-toggle", &["a".into(), "b".into()], 2);
        assert_eq!(many.title, "Dark mode toggle");
        assert_eq!(many.commits, 2);
    }
}
