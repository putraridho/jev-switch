//! A session's own worktree: what to call its branch, where it lives, the phases it goes
//! through and every sentence the Branch block says about them. Pure: git, the clock and the
//! disk come in through `application::worktrees`.

use std::path::{Path, PathBuf};

/// The kind of work a session branch holds: the `<type>/` that starts its name, from the
/// usual conventional-commit types.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BranchType {
    /// New behaviour (the default).
    Feat,
    /// A bug fixed.
    Bugfix,
    /// Documentation only.
    Docs,
    /// Code reshaped without changing behaviour.
    Refactor,
    /// Tests only.
    Test,
    /// Faster or lighter.
    Perf,
    /// Upkeep: dependencies, build, tooling.
    Chore,
}

impl BranchType {
    /// The name's first part, `feat`, `bugfix`, ….
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Feat => "feat",
            Self::Bugfix => "bugfix",
            Self::Docs => "docs",
            Self::Refactor => "refactor",
            Self::Test => "test",
            Self::Perf => "perf",
            Self::Chore => "chore",
        }
    }

    /// The type a word of the title points to, if any ("fix", "bug", "crash" are a bugfix; "docs",
    /// "readme" are docs; …).
    fn of_word(word: &str) -> Option<Self> {
        Some(match word {
            "fix" | "fixes" | "bugfix" | "fixed" | "bug" | "bugs" | "broken" | "crash" | "crashes" | "regression" => Self::Bugfix,
            "doc" | "docs" | "document" | "documentation" | "readme" | "changelog" => Self::Docs,
            "refactor" | "restructure" | "cleanup" | "rename" => Self::Refactor,
            "test" | "tests" | "testing" => Self::Test,
            "perf" | "speed" | "faster" | "slow" | "optimize" | "optimise" => Self::Perf,
            "chore" | "bump" | "deps" | "dependencies" | "upgrade" => Self::Chore,
            "feat" | "feature" | "add" => Self::Feat,
            _ => return None,
        })
    }
}

/// The most words of the title a branch name keeps.
const NAME_WORDS: usize = 4;

/// Words too small, or too chatty, to name a branch after.
const SMALL_WORDS: [&str; 26] = [
    "a", "an", "the", "in", "on", "of", "to", "for", "and", "or", "with", "at", "by", "from", "into", "is", "it", "as", "please", "can", "could", "would", "you", "i", "we", "my",
];

/// Words that only say the type, dropped from the description when they lead the title
/// ("Fix the export button" is `bugfix/export-button`, not `bugfix/fix-export-button`).
const TYPE_VERBS: [&str; 8] = ["fix", "bugfix", "feat", "add", "refactor", "document", "test", "chore"];

/// A title's words for a branch: lowercase, small words dropped.
fn title_words(title: &str) -> Vec<String> {
    title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .filter(|word| !SMALL_WORDS.contains(&word.as_str()))
        .collect()
}

/// The kind of work a title asks for: the first of its words that names a type, else `feat`.
pub fn branch_type(title: &str) -> BranchType {
    title_words(title).iter().find_map(|word| BranchType::of_word(word)).unwrap_or(BranchType::Feat)
}

/// The short kebab description a branch takes from `title`: up to four of its words, without
/// a leading word that only says the type ("Fix the export button" is `export-button`), or
/// `session` when nothing is left.
pub fn branch_description(title: &str) -> String {
    let all = title_words(title);
    let lead = usize::from(all.first().is_some_and(|word| TYPE_VERBS.contains(&word.as_str())) && all.len() > 1);
    let words: Vec<&str> = all.iter().skip(lead).take(NAME_WORDS).map(String::as_str).collect();
    if words.is_empty() {
        "session".to_owned()
    } else {
        words.join("-")
    }
}

/// The first of `first`, `first-2`, `first-3` … that `taken` says is free.
pub fn free_name(first: String, taken: impl Fn(&str) -> bool) -> String {
    if !taken(&first) {
        return first;
    }
    (2..).map(|n| format!("{first}-{n}")).find(|name| !taken(name)).unwrap_or(first)
}

/// The branch a session gets, `<type>/<short-kebab-description>`: the type from the title's
/// words (a bugfix, docs, … and otherwise `feat`), then up to four words of the title, lowercase,
/// small words dropped ("Dark-mode toggle in Settings" is `feat/dark-mode-toggle-settings`).
/// When `taken` says the name exists, `-2`, `-3` … is added until one is free.
pub fn branch_name(title: &str, taken: impl Fn(&str) -> bool) -> String {
    free_name(format!("{}/{}", branch_type(title).as_str(), branch_description(title)), taken)
}

/// The branch a fork gets: the parent's, with `-fork` (then `-fork-2`, …) added.
pub fn fork_name(parent: &str, taken: impl Fn(&str) -> bool) -> String {
    free_name(format!("{parent}-fork"), taken)
}

/// Where a session's worktree lives: `<root>/<repo folder name>/<the branch, / as ->`
/// (`feat/dark-mode` is `…/jev-switch/feat-dark-mode`, so `bugfix/x` and `feat/x` stay apart).
pub fn worktree_path(root: &Path, repo: &Path, branch: &str) -> PathBuf {
    let repo_name = repo.file_name().map_or_else(|| "repo".to_owned(), |name| name.to_string_lossy().into_owned());
    root.join(repo_name).join(branch.replace('/', "-"))
}

/// Where in its life the session's worktree is.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Phase {
    /// Being made, on the first send.
    Creating {
        /// The commit it starts from, short.
        sha: String,
    },
    /// In use.
    Working {
        /// Commits the branch has over the base.
        commits: u32,
        /// Commits not pushed.
        unpushed: u32,
        /// Files not committed.
        uncommitted: u32,
    },
    /// The base moved on, and one of its new commits touches a file this branch changes too.
    Behind {
        /// Commits the branch has over the base.
        commits: u32,
        /// Files not committed.
        uncommitted: u32,
        /// New commits on the base.
        moved: u32,
        /// A file both changed.
        file: String,
    },
    /// A pull request exists: merging goes through it.
    PullRequest {
        /// Its number.
        number: u32,
        /// "Approved".
        state: String,
        /// Commits, all pushed.
        pushed: u32,
        /// Checks that passed.
        checks: u32,
    },
    /// Merged into the base.
    Merged {
        /// When ("4:12 PM").
        at: String,
    },
    /// Merged, and the worktree removed.
    Removed {
        /// When it merged.
        merged_at: String,
        /// When the folder went.
        removed_at: String,
    },
    /// The folder was deleted outside Flashboard.
    Gone {
        /// The commits the branch keeps.
        commits: u32,
    },
    /// Forked from another session's worktree, as it was before a turn.
    Forked {
        /// The branch it forked from.
        from: String,
        /// The turn it forked before (from 1).
        before: usize,
    },
    /// The session works in your folder, not in a worktree of its own.
    Folder {
        /// Files not staged.
        not_staged: u32,
        /// Other sessions working in the same folder.
        others: u32,
    },
    /// The folder is not a git folder.
    NoGit,
}

/// A number and what it counts ("2" "not committed").
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Count {
    /// The number, or a word ("Nothing").
    pub n: String,
    /// What it counts.
    pub what: String,
}

fn count(n: impl ToString, what: impl Into<String>) -> Count {
    Count { n: n.to_string(), what: what.into() }
}

/// A piece of a sentence, and whether it is a path or a commit (mono).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Span {
    /// The text.
    pub text: String,
    /// Drawn in DM Mono.
    pub mono: bool,
}

impl Span {
    fn plain(text: impl Into<String>) -> Self {
        Self { text: text.into(), mono: false }
    }

    fn mono(text: impl Into<String>) -> Self {
        Self { text: text.into(), mono: true }
    }
}

/// The tone of a note line.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tone {
    /// Muted.
    Plain,
    /// Added green: a good thing happened.
    Ok,
    /// Faint: a side remark.
    Faint,
}

/// One line under the block's counts.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Note {
    /// Its tone.
    pub tone: Tone,
    /// Its words.
    pub spans: Vec<Span>,
}

impl Note {
    fn of(tone: Tone, text: impl Into<String>) -> Self {
        Self { tone, spans: vec![Span::plain(text)] }
    }
}

/// Everything the Branch block shows of a session's worktree.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorktreeView {
    /// The branch (`feat/dark-mode-toggle-settings`); in your folder, the folder's branch.
    pub branch: String,
    /// The branch it started from ("main").
    pub base: String,
    /// The worktree's folder, as shown ("~/.local/state/jev-router/worktrees/jev-switch/…").
    pub path: String,
    /// Lines added against the base.
    pub added: u32,
    /// Lines removed against the base.
    pub removed: u32,
    /// Where it is.
    pub phase: Phase,
}

impl WorktreeView {
    /// The right of the caps line: "own worktree · from main".
    pub fn caps(&self) -> String {
        match &self.phase {
            Phase::Creating { .. } | Phase::Working { .. } | Phase::Behind { .. } | Phase::PullRequest { .. } => format!("own worktree · from {}", self.base),
            Phase::Forked { .. } => "own worktree · forked".to_owned(),
            Phase::Merged { .. } => "own worktree · merged".to_owned(),
            Phase::Removed { .. } => "merged · worktree removed".to_owned(),
            Phase::Gone { .. } => "own worktree".to_owned(),
            Phase::Folder { .. } => "in your folder".to_owned(),
            Phase::NoGit => String::new(),
        }
    }

    /// The counts line.
    pub fn counts(&self) -> Vec<Count> {
        match &self.phase {
            Phase::Working { unpushed, uncommitted, .. } => vec![count(unpushed, if *unpushed == 1 { "commit not pushed" } else { "commits not pushed" }), count(uncommitted, "not committed")],
            Phase::Behind { commits, uncommitted, .. } => vec![count(commits, if *commits == 1 { "commit" } else { "commits" }), count(uncommitted, "not committed")],
            Phase::PullRequest { pushed, .. } => vec![count("Nothing", "to commit"), count(pushed, if *pushed == 1 { "commit, all pushed" } else { "commits, all pushed" })],
            Phase::Folder { not_staged, .. } => vec![count(not_staged, "not staged")],
            _ => Vec::new(),
        }
    }

    /// The lines under the counts and the buttons, in order.
    pub fn notes(&self) -> Vec<Note> {
        match &self.phase {
            Phase::Creating { sha } => vec![
                Note { tone: Tone::Plain, spans: vec![Span::plain(format!("Making the worktree from {} at ", self.base)), Span::mono(sha.clone())] },
                Note::of(Tone::Faint, "Linking node_modules from your folder, so checks run without a fresh install."),
            ],
            Phase::Behind { moved, file, .. } => vec![Note {
                tone: Tone::Plain,
                spans: vec![Span::plain(format!("{} has {moved} new commits since this branch started, and one changes ", self.base)), Span::mono(file.clone()), Span::plain(" too.")],
            }],
            Phase::Merged { at } => vec![Note::of(Tone::Ok, format!("✓ Merged into {} at {at}", self.base)), Note::of(Tone::Faint, "The branch stays. Removing frees the folder; Settings can do this for you after a merge.")],
            Phase::Removed { merged_at, removed_at } => vec![Note::of(Tone::Plain, format!("Merged into {} at {merged_at}. The worktree was removed at {removed_at}; the branch is kept.", self.base))],
            Phase::Gone { commits } => vec![Note::of(
                Tone::Plain,
                format!("The branch and its {commits} commit{} {} safe. Recreate it to keep working; anything that wasn't committed went with the folder.", if *commits == 1 { "" } else { "s" }, if *commits == 1 { "is" } else { "are" }),
            )],
            Phase::Forked { from, before } => vec![Note { tone: Tone::Plain, spans: vec![Span::plain("From "), Span::mono(from.clone()), Span::plain(format!(" as it was before turn {before}."))] }],
            Phase::Folder { others, .. } if *others > 0 => vec![Note::of(
                Tone::Plain,
                format!("{others} other session{} also work{} in this folder, so you may see each other's edits.", if *others == 1 { "" } else { "s" }, if *others == 1 { "s" } else { "" }),
            )],
            Phase::NoGit => vec![Note::of(Tone::Plain, "Sessions here work in the folder directly. Rewind still puts files back; fork shares the folder.")],
            Phase::Working { .. } | Phase::PullRequest { .. } | Phase::Folder { .. } => Vec::new(),
        }
    }

    /// "Review changes" is offered while the worktree or folder has something to review.
    pub fn reviewable(&self) -> bool {
        matches!(self.phase, Phase::Working { .. } | Phase::Behind { .. } | Phase::PullRequest { .. } | Phase::Folder { .. } | Phase::Forked { .. })
    }

    /// What the block's menu offers in this phase, by action.
    pub fn menu(&self) -> Vec<MenuAction> {
        let mut menu = Vec::new();
        if matches!(self.phase, Phase::Working { .. } | Phase::PullRequest { .. } | Phase::Merged { .. }) {
            menu.push(MenuAction::UpdateFromBase);
        }
        if self.has_folder() {
            menu.extend([MenuAction::OpenInFiles, MenuAction::OpenInTerminal, MenuAction::CopyPath, MenuAction::RenameBranch, MenuAction::RemoveWorktree]);
        }
        menu
    }

    /// Whether "Merge into main…" has anything to bring: a branch with no commits over the base
    /// and nothing uncommitted would merge nothing, so the block offers [`NOTHING_TO_MERGE`].
    pub fn mergeable(&self) -> bool {
        match &self.phase {
            Phase::Working { commits, uncommitted, .. } | Phase::Behind { commits, uncommitted, .. } => has_work(*commits, *uncommitted),
            Phase::PullRequest { .. } => true,
            _ => false,
        }
    }

    /// Whether there is a worktree folder on disk to act on.
    pub fn has_folder(&self) -> bool {
        matches!(self.phase, Phase::Working { .. } | Phase::Behind { .. } | Phase::PullRequest { .. } | Phase::Merged { .. })
    }
}

/// The line over the box of a session whose worktree was removed: `gone` the old folder,
/// `now` where its next turns run, both as shown.
pub fn removed_line(gone: &str, now: &str) -> String {
    format!("This session's worktree ({gone}) was removed. Its transcript is kept; new turns run in {now}.")
}

/// Files that belong to this machine, not to the work: Claude Code's local settings, where
/// "always allow" keeps its rules. A merge never lands them and a worktree does not count them
/// as work; their rules go with a session between your folder and its worktrees instead.
pub const MACHINE_FILES: [&str; 1] = [".claude/settings.local.json"];

/// Whether `file` (as git names it, from the top of the repository) is one of [`MACHINE_FILES`].
pub fn is_machine_file(file: &str) -> bool {
    MACHINE_FILES.contains(&file)
}

/// Whether your folder can take a merge now.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FolderCheck {
    /// On the base, nothing open, and no uncommitted edit to a file the merge changes.
    Clear,
    /// It can't start: on another branch, or a merge or rebase is open (the sentence says which).
    Busy(String),
    /// Uncommitted edits in your folder to files the merge changes too.
    InTheWay(Vec<String>),
}

impl FolderCheck {
    /// The check of a folder whose `dirty` files are not committed, against the `changed` files
    /// the merge brings, once it is on the base with nothing open.
    pub fn of(dirty: &[String], changed: &[String]) -> Self {
        let clash: Vec<String> = dirty.iter().filter(|file| !is_machine_file(file) && changed.contains(file)).cloned().collect();
        if clash.is_empty() {
            Self::Clear
        } else {
            Self::InTheWay(clash)
        }
    }

    /// What stops a merge, as the sentence that says so; `None` when nothing does.
    pub fn stop(&self) -> Option<String> {
        match self {
            Self::Clear => None,
            Self::Busy(why) => Some(why.clone()),
            Self::InTheWay(files) => {
                let first = files.first().map_or("", String::as_str);
                let more = match files.len() {
                    0 | 1 => String::new(),
                    2 => " and 1 more file".to_owned(),
                    n => format!(" and {} more files", n - 1),
                };
                Some(format!("Your folder has uncommitted edits to {first}{more}, which this merge changes too. Commit them or set them aside first; nothing was changed."))
            }
        }
    }
}

/// The disabled merge button's words while the branch has nothing to merge.
pub const NOTHING_TO_MERGE: &str = "Nothing to merge yet";

/// Whether a branch with `commits` over its base and `uncommitted` files has anything to merge.
pub fn has_work(commits: u32, uncommitted: u32) -> bool {
    commits > 0 || uncommitted > 0
}

/// What the Remove worktree confirmation says before the folder goes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Removal {
    /// The branch the worktree is on.
    pub branch: String,
    /// The base it would merge into.
    pub base: String,
    /// Sessions that work in this worktree, this one included.
    pub sessions: usize,
    /// Commits the branch has over the base (they stay on the branch).
    pub commits: u32,
    /// Files not committed (removing refuses while there are any).
    pub uncommitted: u32,
}

impl Removal {
    /// What removing the worktree of `view` would take, with `sessions` working in it; `None`
    /// when there is no worktree folder to remove.
    pub fn of(view: &WorktreeView, sessions: usize) -> Option<Self> {
        let (commits, uncommitted) = match &view.phase {
            Phase::Working { commits, uncommitted, .. } | Phase::Behind { commits, uncommitted, .. } => (*commits, *uncommitted),
            Phase::PullRequest { pushed, .. } => (*pushed, 0),
            Phase::Merged { .. } => (0, 0),
            _ => return None,
        };
        Some(Self { branch: view.branch.clone(), base: view.base.clone(), sessions: sessions.max(1), commits, uncommitted })
    }

    /// The dialog's title: "Remove the worktree for feat/x?".
    pub fn title(&self) -> String {
        format!("Remove the worktree for {}?", self.branch)
    }

    /// The dialog's lines, in order: who uses it, then what is in it.
    pub fn lines(&self) -> Vec<String> {
        let plural = |n: u32| if n == 1 { "" } else { "s" };
        let mut lines = vec![match self.sessions {
            0 | 1 => "Only this session works in it. It keeps its transcript and carries on in your folder.".to_owned(),
            n => format!("{n} sessions work in it. They keep their transcripts and carry on in your folder."),
        }];
        lines.push(if self.commits > 0 {
            format!("{} has {} commit{} not merged into {}. The branch keeps them; only the folder goes.", self.branch, self.commits, plural(self.commits), self.base)
        } else {
            format!("Nothing on {} is waiting to merge into {}.", self.branch, self.base)
        });
        if self.uncommitted > 0 {
            lines.push(format!("{} file{} not committed. Commit or discard {} first: removing would lose {}.", self.uncommitted, plural(self.uncommitted), if self.uncommitted == 1 { "it" } else { "them" }, if self.uncommitted == 1 { "it" } else { "them" }));
        }
        lines
    }

    /// Whether the folder can go now: git refuses while files are not committed.
    pub fn allowed(&self) -> bool {
        self.uncommitted == 0
    }
}

/// What the new-session rail offers before the first send.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Choosing {
    /// The choice now.
    pub choice: Where,
    /// The branch a worktree would start from ("main").
    pub base: String,
    /// Your folder's uncommitted files, and whether they come along.
    pub bring: Option<(u32, bool)>,
}

/// The turn the Branch block's "Update from main" sends in the worktree.
pub fn update_prompt(base: &str) -> String {
    format!("Bring {base} into this branch, and resolve any conflicts.")
}

/// Something the block's ⋯ menu does.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MenuAction {
    /// Bring the base into the branch, as a turn in the worktree.
    UpdateFromBase,
    /// Show the worktree in Finder, Explorer or Files.
    OpenInFiles,
    /// A terminal in the worktree.
    OpenInTerminal,
    /// Copy the worktree's path.
    CopyPath,
    /// Rename the branch until its first push.
    RenameBranch,
    /// Remove the worktree (never the branch, never uncommitted work).
    RemoveWorktree,
}

impl MenuAction {
    /// Every item, in the order the menu draws them.
    pub const ALL: [Self; 6] = [Self::UpdateFromBase, Self::OpenInFiles, Self::OpenInTerminal, Self::CopyPath, Self::RenameBranch, Self::RemoveWorktree];

    /// Its label; `files` names the file manager ("Explorer").
    pub fn label(self, files: &str) -> String {
        match self {
            Self::UpdateFromBase => "Update from main".to_owned(),
            Self::OpenInFiles => format!("Open in {files}"),
            Self::OpenInTerminal => "Open in terminal".to_owned(),
            Self::CopyPath => "Copy worktree path".to_owned(),
            Self::RenameBranch => "Rename branch…".to_owned(),
            Self::RemoveWorktree => "Remove worktree…".to_owned(),
        }
    }

    /// A rule is drawn above it.
    pub fn separated(self) -> bool {
        self == Self::RemoveWorktree
    }
}

/// What the file manager is called on this system.
pub fn file_manager(mac: bool, windows: bool) -> &'static str {
    if mac {
        "Finder"
    } else if windows {
        "Explorer"
    } else {
        "Files"
    }
}

/// Where a new session works, chosen in the rail before its first send.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Where {
    /// A worktree of its own.
    #[default]
    Worktree,
    /// Your folder.
    Folder,
}

impl Where {
    /// The two choices, in the order drawn.
    pub const ALL: [Self; 2] = [Self::Worktree, Self::Folder];

    /// Its label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Worktree => "Its own worktree",
            Self::Folder => "Your folder",
        }
    }
}

/// How a merge is done (keys 1 to 3 in the merge sheet).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MergeChoice {
    /// Merge the branch into the base; fast-forward when it can.
    Merge,
    /// A 3-way apply of the changes onto the folder, with no commits.
    ChangesOnly,
    /// Push the branch and open the pull request form.
    PullRequest,
}

impl MergeChoice {
    /// The three, in the order drawn.
    pub const ALL: [Self; 3] = [Self::Merge, Self::ChangesOnly, Self::PullRequest];

    /// Its key.
    pub fn key(self) -> u8 {
        match self {
            Self::Merge => 1,
            Self::ChangesOnly => 2,
            Self::PullRequest => 3,
        }
    }

    /// The choice a key picks.
    pub fn of_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|choice| choice.key().to_string() == key)
    }

    /// Its title.
    pub fn title(self) -> &'static str {
        match self {
            Self::Merge => "Merge the branch",
            Self::ChangesOnly => "Bring the changes only",
            Self::PullRequest => "Open a pull request",
        }
    }

    /// The small tag after the title.
    pub fn tag(self) -> Option<&'static str> {
        matches!(self, Self::Merge).then_some("keeps the commits")
    }

    /// The button that runs it ("Merge").
    pub fn button(self) -> &'static str {
        match self {
            Self::Merge => "Merge",
            Self::ChangesOnly => "Bring changes",
            Self::PullRequest => "Open pull request",
        }
    }
}

/// The merge sheet's facts and choice.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Merge {
    /// The branch.
    pub branch: String,
    /// The base it merges into.
    pub base: String,
    /// Your folder, as shown ("~/src/jev-switch").
    pub folder: String,
    /// Commits the branch has over the base.
    pub commits: u32,
    /// Files not committed yet in the worktree.
    pub uncommitted: u32,
    /// The base moved on: new commits, and a file both changed.
    pub behind: Option<Behind>,
    /// Whether your folder can take the merge now.
    pub ready: FolderCheck,
    /// Remove the worktree after merging (the branch stays).
    pub remove_after: bool,
    /// The choice that Enter runs.
    pub choice: MergeChoice,
}

/// How the base moved on.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Behind {
    /// New commits on the base.
    pub moved: u32,
    /// A file they and the branch both changed.
    pub file: String,
}

impl Merge {
    /// The sheet's title.
    pub fn title(&self) -> String {
        format!("Merge into {}", self.base)
    }

    /// "feat/… → main · ~/src/jev-switch".
    pub fn subtitle(&self) -> String {
        format!("{} → {} · {}", self.branch, self.base, self.folder)
    }

    /// What a choice does, in this branch's numbers.
    pub fn help(&self, choice: MergeChoice) -> String {
        let commits = format!("{} commit", self.commits) + if self.commits == 1 { "" } else { "s" };
        let files = format!("{} file", self.uncommitted) + if self.uncommitted == 1 { "" } else { "s" };
        match choice {
            MergeChoice::Merge if self.uncommitted == 0 => format!("{} gets the branch's {commits}.", self.base),
            MergeChoice::Merge if self.commits == 0 => format!("The {files} not committed yet are committed on the branch, and {} gets that commit.", self.base),
            MergeChoice::Merge => format!("The {files} not committed yet are committed on the branch first, then {} gets the branch's {commits} and that one.", self.base),
            MergeChoice::ChangesOnly => "Everything lands in your folder as uncommitted changes, with no commits. Handy when you want to look in your editor first.".to_owned(),
            MergeChoice::PullRequest => format!("Pushes the branch and opens the pull request form. {} stays as it is.", self.base),
        }
    }

    /// Whether your folder is ready for the merge.
    pub fn folder_clear(&self) -> bool {
        self.ready == FolderCheck::Clear
    }

    /// The line above the check box: your folder is ready, or what is in the way. A pull
    /// request leaves your folder alone, so then nothing is.
    pub fn folder_line(&self) -> String {
        match self.ready.stop() {
            Some(stop) if self.choice != MergeChoice::PullRequest => stop.replace("; nothing was changed.", "."),
            _ if self.choice == MergeChoice::PullRequest => format!("Your folder stays as it is; {} changes only when the pull request is merged.", self.base),
            _ => format!("✓ Your folder is on {} with nothing in the way.", self.base),
        }
    }

    /// Whether the picked way can run now: a pull request always, the others when your folder
    /// is ready.
    pub fn can_run(&self) -> bool {
        self.choice == MergeChoice::PullRequest || self.folder_clear()
    }

    /// The first paragraph when the base moved on.
    pub fn behind_lines(&self) -> Option<(String, String)> {
        let behind = self.behind.as_ref()?;
        Some((
            format!("{} has moved on: {} new commits, and one of them changes {}, which this branch changes too.", self.base, behind.moved, behind.file),
            format!("Bring {} into the branch first. Claude does it in the worktree as a turn you can read and review; your folder isn't touched until you merge.", self.base),
        ))
    }

    /// The footnote left of the buttons.
    pub const FOOTNOTE: &'static str = "Nothing is pushed unless you pick 3.";

    /// Picks `choice`.
    pub fn pick(&mut self, choice: MergeChoice) {
        self.choice = choice;
    }

    /// Whether the branch has anything to merge (the sheet is not offered otherwise).
    pub fn has_work(&self) -> bool {
        has_work(self.commits, self.uncommitted)
    }

    /// The line after a merge landed in the base (shown after a ✓), `removed` saying whether the worktree went.
    pub fn landed(&self, choice: MergeChoice, removed: bool) -> String {
        let what = match choice {
            MergeChoice::ChangesOnly => format!("Brought the changes of {} into your folder on {}, uncommitted.", self.branch, self.base),
            _ => format!("Merged {} into {}.", self.branch, self.base),
        };
        if removed {
            format!("{what} The worktree was removed; this session carries on in your folder.")
        } else {
            what
        }
    }

    /// The line after the branch was pushed, `opened` saying whether the pull request page opened.
    pub fn pushed(&self, opened: bool) -> String {
        if opened {
            format!("Pushed {}. The pull request form opened in your browser.", self.branch)
        } else {
            format!("Pushed {}. Open a pull request into {} on your Git host.", self.branch, self.base)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_branch_is_named_type_slash_up_to_four_words_of_the_title() {
        assert_eq!(branch_name("Dark-mode toggle in Settings", |_| false), "feat/dark-mode-toggle-settings");
        assert_eq!(branch_name("Why is Antigravity cold-starting? Please look at it now", |_| false), "feat/why-antigravity-cold-starting");
        assert_eq!(branch_name("???", |_| false), "feat/session");
        assert_eq!(branch_name("Fix the Safari export button", |_| false), "bugfix/safari-export-button");
        assert_eq!(branch_name("The export button crashes on Safari", |_| false), "bugfix/export-button-crashes-safari");
        assert_eq!(branch_name("Update the README for install", |_| false), "docs/update-readme-install");
        assert_eq!(branch_name("Refactor the session store", |_| false), "refactor/session-store");
        assert_eq!(branch_name("Bump tokio", |_| false), "chore/bump-tokio");
        assert_eq!(branch_name("Fix", |_| false), "bugfix/fix");
    }

    #[test]
    fn a_clash_adds_a_number_and_a_fork_adds_fork() {
        let taken = |name: &str| name == "bugfix/bug" || name == "bugfix/bug-2";
        assert_eq!(branch_name("Fix the bug", taken), "bugfix/bug-3");
        assert_eq!(fork_name("bugfix/bug", |_| false), "bugfix/bug-fork");
        assert_eq!(fork_name("bugfix/bug", |n| n == "bugfix/bug-fork"), "bugfix/bug-fork-2");
    }

    #[test]
    fn a_worktree_lives_under_the_repo_folder_name() {
        let path = worktree_path(Path::new("/s/worktrees"), Path::new("/home/r/src/jev-switch"), "feat/dark-mode-toggle");
        assert_eq!(path, Path::new("/s/worktrees/jev-switch/feat-dark-mode-toggle"));
    }

    fn working() -> WorktreeView {
        WorktreeView { branch: "feat/x".into(), base: "main".into(), path: "~/w".into(), added: 20, removed: 2, phase: Phase::Working { commits: 1, unpushed: 1, uncommitted: 2 } }
    }

    #[test]
    fn the_working_block_counts_and_offers_the_menu() {
        let view = working();
        assert_eq!(view.caps(), "own worktree · from main");
        assert_eq!(view.counts(), vec![count(1, "commit not pushed"), count(2, "not committed")]);
        assert_eq!(view.menu().len(), 6);
        assert!(MenuAction::RemoveWorktree.separated());
        assert_eq!(MenuAction::OpenInFiles.label(file_manager(false, true)), "Open in Explorer");
    }

    #[test]
    fn a_removed_or_gone_worktree_has_no_folder_to_act_on() {
        let mut view = working();
        view.phase = Phase::Gone { commits: 2 };
        assert!(view.menu().is_empty());
        assert!(view.notes()[0].spans[0].text.contains("2 commits are safe"));
    }

    #[test]
    fn a_merge_says_what_each_choice_does() {
        let merge = Merge { branch: "feat/x".into(), base: "main".into(), folder: "~/src".into(), commits: 1, uncommitted: 2, behind: None, ready: FolderCheck::Clear, remove_after: true, choice: MergeChoice::Merge };
        assert_eq!(merge.help(MergeChoice::Merge), "The 2 files not committed yet are committed on the branch first, then main gets the branch's 1 commit and that one.");
        let only_edits = Merge { commits: 0, ..merge.clone() };
        assert_eq!(only_edits.help(MergeChoice::Merge), "The 2 files not committed yet are committed on the branch, and main gets that commit.");
        assert_eq!(MergeChoice::of_key("3"), Some(MergeChoice::PullRequest));
        assert_eq!(MergeChoice::of_key("4"), None);
    }

    #[test]
    fn the_sheet_says_what_is_in_the_way_and_runs_only_when_nothing_is() {
        let mut merge = Merge { branch: "feat/x".into(), base: "main".into(), folder: "~/src".into(), commits: 1, uncommitted: 0, behind: None, ready: FolderCheck::Clear, remove_after: true, choice: MergeChoice::Merge };
        assert_eq!(merge.folder_line(), "✓ Your folder is on main with nothing in the way.");
        assert!(merge.can_run());
        merge.ready = FolderCheck::of(&["src/todos.js".into(), "notes.txt".into(), MACHINE_FILES[0].into()], &["src/todos.js".into(), MACHINE_FILES[0].into()]);
        assert_eq!(merge.ready, FolderCheck::InTheWay(vec!["src/todos.js".into()]), "only files the merge changes, never the machine's settings");
        assert_eq!(merge.folder_line(), "Your folder has uncommitted edits to src/todos.js, which this merge changes too. Commit them or set them aside first.");
        assert!(!merge.can_run());
        merge.pick(MergeChoice::PullRequest);
        assert!(merge.can_run(), "a pull request leaves your folder alone");
        assert!(merge.folder_line().starts_with("Your folder stays as it is"));
        assert_eq!(FolderCheck::InTheWay(vec!["a".into(), "b".into(), "c".into()]).stop().as_deref(), Some("Your folder has uncommitted edits to a and 2 more files, which this merge changes too. Commit them or set them aside first; nothing was changed."));
        assert_eq!(FolderCheck::of(&["notes.txt".into()], &["a.txt".into()]), FolderCheck::Clear);
    }

    #[test]
    fn merge_is_offered_only_when_the_branch_has_something_to_merge() {
        let mut view = working();
        assert!(view.mergeable());
        view.phase = Phase::Working { commits: 0, unpushed: 0, uncommitted: 0 };
        assert!(!view.mergeable());
        view.phase = Phase::Working { commits: 0, unpushed: 0, uncommitted: 1 };
        assert!(view.mergeable());
        let empty = Merge { branch: "feat/x".into(), base: "main".into(), folder: "~/src".into(), commits: 0, uncommitted: 0, behind: None, ready: FolderCheck::Clear, remove_after: true, choice: MergeChoice::Merge };
        assert!(!empty.has_work());
    }

    #[test]
    fn a_session_whose_worktree_went_says_where_it_runs_now() {
        assert_eq!(removed_line("~/w/feat-x", "~/src/app"), "This session's worktree (~/w/feat-x) was removed. Its transcript is kept; new turns run in ~/src/app.");
    }

    #[test]
    fn a_landed_or_pushed_merge_says_what_happened() {
        let merge = Merge { branch: "feat/x".into(), base: "main".into(), folder: "~/src".into(), commits: 1, uncommitted: 0, behind: None, ready: FolderCheck::Clear, remove_after: true, choice: MergeChoice::Merge };
        assert_eq!(merge.landed(MergeChoice::Merge, true), "Merged feat/x into main. The worktree was removed; this session carries on in your folder.");
        assert_eq!(merge.landed(MergeChoice::Merge, false), "Merged feat/x into main.");
        assert!(merge.pushed(false).contains("Open a pull request into main"));
    }

    #[test]
    fn removing_a_worktree_names_the_branch_its_sessions_and_its_work() {
        let removal = Removal { branch: "feat/x".into(), base: "main".into(), sessions: 2, commits: 3, uncommitted: 0 };
        assert_eq!(removal.title(), "Remove the worktree for feat/x?");
        assert_eq!(removal.lines(), vec![
            "2 sessions work in it. They keep their transcripts and carry on in your folder.".to_owned(),
            "feat/x has 3 commits not merged into main. The branch keeps them; only the folder goes.".to_owned(),
        ]);
        assert!(removal.allowed());
        let dirty = Removal { sessions: 1, commits: 0, uncommitted: 1, ..removal };
        assert_eq!(dirty.lines().len(), 3);
        assert!(dirty.lines()[2].starts_with("1 file not committed."));
        assert!(!dirty.allowed());
        assert_eq!(Removal::of(&working(), 0).map(|r| (r.sessions, r.commits, r.uncommitted)), Some((1, 1, 2)));
        let mut gone = working();
        gone.phase = Phase::Gone { commits: 1 };
        assert_eq!(Removal::of(&gone, 1), None);
    }
}
