//! A session that works across several repositories: the first is where turns start, the
//! others are folders every turn may read and edit too. Each git repository gets its own
//! worktree on one branch name. This is what the rail's Working in block and the merge sheet
//! say about them. Pure: git and the disk come in through `application::repos`.

use std::path::Path;

use super::worktree::{Behind, Count, MergeChoice, Note, Span, Tone, Where};

/// A repository's name as the rail writes it: its folder's name.
pub fn repo_name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.to_string_lossy().into_owned(), |name| name.to_string_lossy().into_owned())
}

/// How the sessions list names where a session works: one name, two joined by "+", or the
/// first and how many more ("jev-sync + 2").
pub fn where_label(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [first, second] => format!("{first} + {second}"),
        [first, rest @ ..] => format!("{first} + {}", rest.len()),
    }
}

fn plural(n: u32, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// Where one repository of the session is.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RowPhase {
    /// Its worktree is in use.
    Working {
        /// Commits the branch has over the base.
        commits: u32,
        /// Files not committed.
        uncommitted: u32,
    },
    /// Its base moved on, and one of the new commits touches a file this branch changes too.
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
    /// A git folder edited in place, with no worktree of its own (the session chose your
    /// folders): nothing to merge.
    InPlace {
        /// Files not committed.
        uncommitted: u32,
    },
    /// Its worktree folder was deleted outside Flashboard.
    Gone,
    /// Not a git folder: edited in place, no worktree.
    NoGit,
}

/// One repository in the Working in block.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RepoRow {
    /// Its name ("jev-sync").
    pub name: String,
    /// Where it is.
    pub phase: RowPhase,
    /// Lines added against its base.
    pub added: u32,
    /// Lines removed against its base.
    pub removed: u32,
}

impl RepoRow {
    /// Its counts ("1 commit", "2 not committed"); "Nothing to commit" when it has neither.
    pub fn counts(&self) -> Vec<Count> {
        let (commits, uncommitted) = match &self.phase {
            RowPhase::Working { commits, uncommitted } | RowPhase::Behind { commits, uncommitted, .. } => (*commits, *uncommitted),
            RowPhase::InPlace { uncommitted } => (0, *uncommitted),
            RowPhase::Gone | RowPhase::NoGit => return Vec::new(),
        };
        let mut counts = Vec::new();
        if commits > 0 {
            counts.push(Count { n: commits.to_string(), what: if commits == 1 { "commit" } else { "commits" }.to_owned() });
        }
        if uncommitted > 0 {
            counts.push(Count { n: uncommitted.to_string(), what: "not committed".to_owned() });
        }
        if counts.is_empty() {
            counts.push(Count { n: "Nothing".to_owned(), what: "to commit".to_owned() });
        }
        counts
    }

    /// The line under its name in place of the counts, when its phase has one.
    pub fn note(&self, base: &str) -> Option<Note> {
        match &self.phase {
            RowPhase::Behind { moved, file, .. } => Some(Note {
                tone: Tone::Plain,
                spans: vec![Span { text: format!("{base} has {}, and one changes ", plural(*moved, "new commit", "new commits")), mono: false }, Span { text: file.clone(), mono: true }, Span { text: " too.".to_owned(), mono: false }],
            }),
            RowPhase::Gone => Some(Note {
                tone: Tone::Plain,
                spans: vec![Span { text: format!("Its worktree folder was deleted outside Flashboard. The branch is safe; turns can't reach {} until you recreate it.", self.name), mono: false }],
            }),
            RowPhase::NoGit => Some(Note { tone: Tone::Plain, spans: vec![Span { text: "Not a git folder, so it's edited in place, shared with other sessions.".to_owned(), mono: false }] }),
            RowPhase::Working { .. } | RowPhase::InPlace { .. } => None,
        }
    }

    /// Whether it has a worktree that can be merged.
    pub fn mergeable(&self) -> bool {
        matches!(self.phase, RowPhase::Working { .. } | RowPhase::Behind { .. })
    }
}

/// What the block's main button does.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Primary {
    /// "Merge into main…": the merge sheet over every repository.
    Merge(String),
    /// "Update jev-sync from main": a turn that brings the base into that repository.
    Update {
        /// The button's words.
        label: String,
        /// The repository.
        repo: String,
    },
}

/// Everything the rail's Working in block shows of a session with two or more repositories.
/// With one repository the Branch block stays as it is.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MultiView {
    /// The branch every worktree is on.
    pub branch: String,
    /// The branch they started from ("main").
    pub base: String,
    /// Every repository, the first where turns start.
    pub rows: Vec<RepoRow>,
    /// Each git repository has its own worktree (else the session edits your folders).
    pub own: bool,
}

impl MultiView {
    /// The right of the caps line.
    pub fn caps(&self) -> String {
        if self.own {
            format!("own worktrees · from {}", self.base)
        } else {
            "your folders".to_owned()
        }
    }

    /// Lines added and removed in every repository, for "Review changes".
    pub fn totals(&self) -> (u32, u32) {
        self.rows.iter().fold((0, 0), |(added, removed), row| (added.saturating_add(row.added), removed.saturating_add(row.removed)))
    }

    /// The main button: bring the base into the first repository that needs it, else merge.
    /// `None` while a worktree is gone: its row has the way forward.
    pub fn primary(&self) -> Option<Primary> {
        if self.rows.iter().any(|row| row.phase == RowPhase::Gone) {
            return None;
        }
        if let Some(row) = self.rows.iter().find(|row| matches!(row.phase, RowPhase::Behind { .. })) {
            return Some(Primary::Update { label: format!("Update {} from {}", row.name, self.base), repo: row.name.clone() });
        }
        let mergeable: Vec<&RepoRow> = self.rows.iter().filter(|row| row.mergeable()).collect();
        match mergeable.as_slice() {
            [] => None,
            [only] if mergeable.len() < self.rows.len() => Some(Primary::Merge(format!("Merge {} into {}…", only.name, self.base))),
            _ => Some(Primary::Merge(format!("Merge into {}…", self.base))),
        }
    }

    /// The first repository whose worktree is gone, for "Recreate …'s worktree".
    pub fn gone(&self) -> Option<&RepoRow> {
        self.rows.iter().find(|row| row.phase == RowPhase::Gone)
    }
}

/// An item of the Working in block's ⋯ menu.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MultiItem {
    /// "Update all from main": a turn that brings the base into every repository.
    UpdateAll,
    /// "Open jev-sync in Files": row `i`'s folder in the file manager.
    Open(usize),
    /// "Copy worktree paths".
    CopyPaths,
    /// "Take jev-sync out…": row `i` leaves the session (its worktree and branch stay).
    TakeOut(usize),
}

impl MultiItem {
    /// Whether a rule goes above it.
    pub fn separated(self) -> bool {
        matches!(self, Self::TakeOut(_))
    }
}

impl MultiView {
    /// The ⋯ menu: update all, open each repository, copy the paths, then take out any but the
    /// first (turns start there, so it stays).
    pub fn menu(&self) -> Vec<MultiItem> {
        let mut items = vec![MultiItem::UpdateAll];
        items.extend((0..self.rows.len()).map(MultiItem::Open));
        items.push(MultiItem::CopyPaths);
        items.extend((1..self.rows.len()).map(MultiItem::TakeOut));
        items
    }

    /// An item's words; `files` is the file manager's name.
    pub fn label(&self, item: MultiItem, files: &str) -> String {
        let name = |i: usize| self.rows.get(i).map_or("", |row| row.name.as_str()).to_owned();
        match item {
            MultiItem::UpdateAll => format!("Update all from {}", self.base),
            MultiItem::Open(i) => format!("Open {} in {files}", name(i)),
            MultiItem::CopyPaths => "Copy worktree paths".to_owned(),
            MultiItem::TakeOut(i) => format!("Take {} out of this session", name(i)),
        }
    }
}

/// The turn that brings the base into the repositories named.
pub fn update_prompt_in(base: &str, repos: &[String]) -> String {
    format!("Bring {base} into this branch in {}, and resolve any conflicts.", repos.join(" and "))
}

/// The choice a new session with two or more repositories makes before its first send.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MultiChoosing {
    /// Every folder, as shown ("~/src/jev-sync"); the first is where turns start.
    pub folders: Vec<String>,
    /// Their own worktrees, or your folders.
    pub choice: Where,
    /// The base the worktrees start from.
    pub base: String,
    /// The first folder's uncommitted files and whether they come along.
    pub bring: Option<(u32, bool)>,
}

impl MultiChoosing {
    /// The right of the caps line ("2 repositories").
    pub fn count(&self) -> String {
        format!("{} repositories", self.folders.len())
    }

    /// The segment's two labels.
    pub fn label(choice: Where) -> &'static str {
        match choice {
            Where::Worktree => "Their own worktrees",
            Where::Folder => "Your folders",
        }
    }

    /// The line under the segment, with the base in mono.
    pub fn line(&self) -> Vec<Span> {
        match self.choice {
            Where::Worktree => vec![
                Span { text: "One branch name in each repository, from its ".to_owned(), mono: false },
                Span { text: self.base.clone(), mono: true },
                Span { text: ", when you send. Your folders stay as they are.".to_owned(), mono: false },
            ],
            Where::Folder => vec![Span { text: "Edits land in your folders, shared with any other session working there.".to_owned(), mono: false }],
        }
    }

    /// Under "Bring my N uncommitted files along": they are all in the first repository.
    pub fn bring_note(&self) -> String {
        let first = self.folders.first().map_or_else(String::new, |folder| repo_name(Path::new(folder)));
        format!("All in {first}. Left off, they stay in your folder.")
    }
}

/// One repository in the merge sheet.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MergeRow {
    /// Its name.
    pub name: String,
    /// "1 commit, 2 not committed".
    pub counts: String,
    /// Lines added.
    pub added: u32,
    /// Lines removed.
    pub removed: u32,
    /// Whether it is merged this time (untick to leave it for later).
    pub ticked: bool,
    /// Its base moved on in a way that needs bringing in first.
    pub behind: Option<Behind>,
}

/// The merge sheet of a session with two or more repositories.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MultiMerge {
    /// The branch every worktree is on.
    pub branch: String,
    /// The base.
    pub base: String,
    /// Every repository with a worktree.
    pub rows: Vec<MergeRow>,
    /// The way picked.
    pub choice: MergeChoice,
    /// Remove the worktrees after merging.
    pub remove_after: bool,
}

impl MultiMerge {
    /// The sheet's rows, from the block's.
    pub fn of(view: &MultiView) -> Option<Self> {
        let rows: Vec<MergeRow> = view
            .rows
            .iter()
            .filter(|row| row.mergeable())
            .map(|row| MergeRow {
                name: row.name.clone(),
                counts: row.counts().iter().map(|c| format!("{} {}", c.n, c.what)).collect::<Vec<_>>().join(", "),
                added: row.added,
                removed: row.removed,
                ticked: true,
                behind: match &row.phase {
                    RowPhase::Behind { moved, file, .. } => Some(Behind { moved: *moved, file: file.clone() }),
                    _ => None,
                },
            })
            .collect();
        (!rows.is_empty()).then(|| Self { branch: view.branch.clone(), base: view.base.clone(), rows, choice: MergeChoice::Merge, remove_after: true })
    }

    /// "Merge into main".
    pub fn title(&self) -> String {
        format!("Merge into {}", self.base)
    }

    /// "feat/sync-theme → main · 2 repositories".
    pub fn subtitle(&self) -> String {
        format!("{} → {} · {}", self.branch, self.base, plural(u32::try_from(self.rows.len()).unwrap_or(u32::MAX), "repository", "repositories"))
    }

    /// The repositories ticked, in order.
    pub fn ticked(&self) -> Vec<&MergeRow> {
        self.rows.iter().filter(|row| row.ticked).collect()
    }

    /// The first ticked repository that needs its base brought in first: nothing merges until
    /// every ticked one is clear, so the repositories never land half done.
    pub fn blocked(&self) -> Option<&MergeRow> {
        self.rows.iter().find(|row| row.ticked && row.behind.is_some())
    }

    /// The line under a row: what's in the way, or that its folder is clear.
    pub fn row_line(&self, row: &MergeRow) -> (bool, String) {
        match &row.behind {
            Some(behind) => (false, format!("{} has {}, and one changes {} too. Update {} first.", self.base, plural(behind.moved, "new commit", "new commits"), behind.file, row.name)),
            None => (true, format!("✓ Your folder is on {} with nothing in the way.", self.base)),
        }
    }

    /// A choice's title.
    pub fn choice_title(choice: MergeChoice) -> &'static str {
        match choice {
            MergeChoice::Merge => "Merge the branches",
            MergeChoice::ChangesOnly => "Bring the changes only",
            MergeChoice::PullRequest => "Open linked pull requests",
        }
    }

    /// What a choice does.
    pub fn help(&self, choice: MergeChoice) -> String {
        match choice {
            MergeChoice::Merge => format!("Each {} gets its branch's commits. Files not committed yet come along as uncommitted changes, ready for you to commit.", self.base),
            MergeChoice::ChangesOnly => "Everything lands in your folders as uncommitted changes, with no commits.".to_owned(),
            MergeChoice::PullRequest => format!("One per repository, each linking to the others. {} stays as it is.", self.base),
        }
    }

    /// The blocked sheet's explanation.
    pub fn blocked_help(&self, row: &MergeRow) -> String {
        format!("Nothing merges until every ticked repository is clear, so they never land half done. Claude brings {} into {} as a turn you can read and review.", self.base, row.name)
    }

    /// The footnote by the buttons.
    pub const FOOTNOTE: &'static str = "Checks every repository first, then merges them all.";

    /// The main button's words; `None` when nothing is ticked.
    pub fn button(&self) -> Option<String> {
        if let Some(row) = self.blocked() {
            return Some(format!("Update {} from {}", row.name, self.base));
        }
        let n = self.ticked().len();
        (n > 0).then(|| match self.choice {
            MergeChoice::Merge => format!("Merge {n}"),
            MergeChoice::ChangesOnly => "Bring changes".to_owned(),
            MergeChoice::PullRequest => format!("Open {}", plural(u32::try_from(n).unwrap_or(u32::MAX), "pull request", "pull requests")),
        })
    }

    /// Ticks or unticks row `i`.
    pub fn toggle(&mut self, i: usize) {
        if let Some(row) = self.rows.get_mut(i) {
            row.ticked = !row.ticked;
        }
    }

    /// Picks a way.
    pub fn pick(&mut self, choice: MergeChoice) {
        self.choice = choice;
    }
}

/// The words a linked pull request's description starts with: the others of the same change.
pub fn linked_body(branch: &str, others: &[String]) -> String {
    format!("Part of one change across repositories, on `{branch}` in each. Goes with: {}.", others.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str, phase: RowPhase) -> RepoRow {
        RepoRow { name: name.into(), phase, added: 12, removed: 3 }
    }

    fn view(rows: Vec<RepoRow>) -> MultiView {
        MultiView { branch: "feat/sync-theme-across-devices".into(), base: "main".into(), rows, own: true }
    }

    #[test]
    fn a_repository_is_named_by_its_folder_and_the_list_joins_or_counts() {
        assert_eq!(repo_name(Path::new("/home/r/src/jev-sync")), "jev-sync");
        assert_eq!(where_label(&["jev-switch".into()]), "jev-switch");
        assert_eq!(where_label(&["jev-switch".into(), "jev-sync".into()]), "jev-switch + jev-sync");
        assert_eq!(where_label(&["jev-sync".into(), "a".into(), "b".into()]), "jev-sync + 2");
    }

    #[test]
    fn a_row_counts_what_it_has_and_says_nothing_to_commit_when_clean() {
        let r = row("jev-switch", RowPhase::Working { commits: 1, uncommitted: 2 });
        assert_eq!(r.counts().iter().map(|c| format!("{} {}", c.n, c.what)).collect::<Vec<_>>(), ["1 commit", "2 not committed"]);
        let r = row("jev-sync", RowPhase::Working { commits: 0, uncommitted: 3 });
        assert_eq!(r.counts().len(), 1);
        let clean = row("x", RowPhase::Working { commits: 0, uncommitted: 0 });
        assert_eq!(clean.counts()[0].n, "Nothing");
    }

    #[test]
    fn the_main_button_updates_the_repository_behind_else_merges_what_can_merge() {
        let mut v = view(vec![row("jev-switch", RowPhase::Working { commits: 1, uncommitted: 2 }), row("jev-sync", RowPhase::Working { commits: 0, uncommitted: 3 })]);
        assert_eq!(v.primary(), Some(Primary::Merge("Merge into main…".into())));
        assert_eq!(v.totals(), (24, 6));
        v.rows[1].phase = RowPhase::Behind { commits: 0, uncommitted: 3, moved: 2, file: "prefs.rs".into() };
        assert_eq!(v.primary(), Some(Primary::Update { label: "Update jev-sync from main".into(), repo: "jev-sync".into() }));
        let note: String = v.rows[1].note("main").unwrap().spans.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(note, "main has 2 new commits, and one changes prefs.rs too.");
        v.rows[1].phase = RowPhase::NoGit;
        assert_eq!(v.primary(), Some(Primary::Merge("Merge jev-switch into main…".into())));
        v.rows[1].phase = RowPhase::Gone;
        assert_eq!(v.primary(), None, "the gone row has the way forward");
        assert_eq!(v.gone().map(|r| r.name.as_str()), Some("jev-sync"));
    }

    #[test]
    fn the_merge_sheet_merges_every_ticked_repository_or_none_while_one_is_behind() {
        let v = view(vec![row("jev-switch", RowPhase::Working { commits: 1, uncommitted: 2 }), row("jev-sync", RowPhase::Behind { commits: 0, uncommitted: 3, moved: 2, file: "src/routes/prefs.rs".into() }), row("notes", RowPhase::NoGit)]);
        let mut sheet = MultiMerge::of(&v).unwrap();
        assert_eq!(sheet.rows.len(), 2, "a folder with no worktree has nothing to merge");
        assert_eq!(sheet.subtitle(), "feat/sync-theme-across-devices → main · 2 repositories");
        assert_eq!(sheet.rows[0].counts, "1 commit, 2 not committed");
        assert_eq!(sheet.blocked().map(|r| r.name.as_str()), Some("jev-sync"));
        assert_eq!(sheet.button().as_deref(), Some("Update jev-sync from main"));
        assert!(!sheet.row_line(&sheet.rows[1]).0);
        sheet.toggle(1);
        assert!(sheet.blocked().is_none(), "an unticked repository waits for later");
        assert_eq!(sheet.button().as_deref(), Some("Merge 1"));
        sheet.pick(MergeChoice::PullRequest);
        assert_eq!(sheet.button().as_deref(), Some("Open 1 pull request"));
        sheet.toggle(0);
        assert_eq!(sheet.button(), None);
    }

    #[test]
    fn the_menu_opens_every_repository_and_takes_out_any_but_the_first() {
        let v = view(vec![row("jev-switch", RowPhase::Working { commits: 1, uncommitted: 0 }), row("jev-sync", RowPhase::Working { commits: 0, uncommitted: 1 })]);
        let labels: Vec<String> = v.menu().into_iter().map(|item| v.label(item, "Files")).collect();
        assert_eq!(labels, ["Update all from main", "Open jev-switch in Files", "Open jev-sync in Files", "Copy worktree paths", "Take jev-sync out of this session"]);
        assert!(update_prompt_in("main", &["jev-sync".into()]).contains("branch in jev-sync,"));
    }

    #[test]
    fn a_new_session_says_how_many_repositories_and_where_the_files_come_from() {
        let choosing = MultiChoosing { folders: vec!["~/src/jev-switch".into(), "~/src/jev-sync".into()], choice: Where::Worktree, base: "main".into(), bring: Some((3, false)) };
        assert_eq!(choosing.count(), "2 repositories");
        assert_eq!(choosing.bring_note(), "All in jev-switch. Left off, they stay in your folder.");
        assert_eq!(choosing.line().iter().map(|s| s.text.as_str()).collect::<String>(), "One branch name in each repository, from its main, when you send. Your folders stay as they are.");
        assert!(linked_body("feat/x", &["jev-sync".into()]).ends_with("Goes with: jev-sync."));
    }
}
