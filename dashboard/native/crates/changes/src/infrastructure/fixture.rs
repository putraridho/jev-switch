//! The design's samples: the branch of the Changes frames (C1 to C5) and the rail's Branch
//! block states, at the design's moment.

use std::path::Path;
use std::sync::Arc;

use crate::application::ports::{Clock, GitError, History, ReadBranch, ReadChanges};
use crate::domain::branch::{Branch, Operation, Situation};
use crate::domain::changes::{ChangeSet, Group, Staging, Totals};
use crate::domain::commit::Commit;
use crate::domain::diff::{DiffLine, FileChange, FileDiff, Hunk, LineKind};
use crate::domain::scope::Scope;
use crate::domain::viewed::Viewed;

/// The design's moment, in seconds since 1970 (10 Dec 2026, 14:00 UTC).
pub const NOW: i64 = 1_796_911_200;

/// Which of the design's branches the samples are.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Sample {
    /// The sheet's branch: 38 files, four commits, three files not committed.
    Sheet,
    /// The Chat rail's branch ("claude/dark-mode-toggle": 1 staged, 1 not staged, 1 commit not pushed).
    Rail,
    /// A branch pushed and clean ("claude/fix-escape", two commits ahead of main).
    Pushed,
    /// A branch equal to main.
    Nothing,
    /// A folder with no repository.
    NotGit,
    /// The branch of an agent in the Agents peek: its name and the lines added and removed
    /// against main, two commits ahead, pushed.
    Agent(&'static str, u32, u32),
    /// One of the sheet's states.
    Case(Case),
}

/// The states of C5 and the cases around them, each opened in the sheet by `--changes <name>`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Case {
    /// A branch equal to main: "Nothing changed yet".
    Clean,
    /// A branch that follows no remote branch.
    NoUpstream,
    /// A bare commit, no branch.
    Detached,
    /// No default branch to measure against: only what is not committed.
    NoBase,
    /// A merge with two conflicts open.
    Merging,
    /// File headers: binary, renamed, deleted, a large diff collapsed.
    Headers,
    /// A diff past what the sheet reads: the rest is left out.
    Huge,
    /// One file too big to show.
    TooBig,
    /// No git program.
    GitMissing,
    /// Git answers with an error.
    GitFailed,
    /// A folder with no repository.
    NotGit,
    /// Git never answers: the sheet stays on its reading state.
    Reading,
}

/// The design's git.
#[derive(Clone, Copy, Debug)]
pub struct DesignGit {
    sample: Sample,
}

/// The fixed clock.
#[derive(Clone, Copy, Debug, Default)]
pub struct DesignClock;

impl Clock for DesignClock {
    fn now(&self) -> i64 {
        NOW
    }
}

impl DesignGit {
    /// The samples of `sample`.
    pub fn new(sample: Sample) -> Self {
        Self { sample }
    }

    /// The viewed marks of the design's frames: the files drawn with a solid dot.
    pub fn viewed() -> Viewed {
        let mut viewed = Viewed::default();
        for file in everything().iter().filter(|file| VIEWED.contains(&file.path.as_str()) || EXTRA_VIEWED.contains(&file.path.as_str())) {
            viewed.mark(file);
        }
        viewed
    }
}

/// Visible files drawn with a solid dot.
const VIEWED: [&str; 4] = [
    "crates/approval/src/interface/server.rs",
    "crates/approval/src/application/mod.rs",
    "crates/approval/src/application/perf_tests.rs",
    "crates/backend/tests/perf.rs",
];

/// Seven of the files under the fold of the list are viewed too (11 of 38).
const EXTRA_VIEWED: [&str; 7] = [
    "crates/routing/src/infrastructure/audit.rs",
    "crates/session/src/domain/transcript.rs",
    "crates/providers/src/domain/cooldown.rs",
    "crates/gateway/src/domain/request.rs",
    "crates/judgment/src/application/judge.rs",
    "crates/tui/src/interface/keys.rs",
    "docs/guide.md",
];

/// The nine files the frames show, in order: path, added, removed, new.
const NAMED: [(&str, u32, u32, bool); 9] = [
    ("crates/approval/src/interface/server.rs", 3, 3, false),
    ("crates/approval/src/application/mod.rs", 2, 0, false),
    ("crates/approval/src/application/perf_tests.rs", 85, 0, true),
    ("crates/approval/src/domain/permission_rule.rs", 35, 13, false),
    ("crates/shared/src/domain/json_object.rs", 53, 0, true),
    ("crates/backend/src/claude/claude_cli.rs", 4, 1, false),
    ("crates/backend/src/claude/stream_events.rs", 56, 6, false),
    ("crates/backend/tests/perf.rs", 37, 0, true),
    ("crates/backend/src/codex/codex_cli.rs", 7, 11, false),
];

/// The other 29: the first five belong to the commit the frames open (C3), the rest to the
/// others.
const OTHERS: [(&str, u32, u32); 29] = [
    ("crates/backend/src/claude/acp_adapter.rs", 13, 12),
    ("crates/backend/src/gemini/acp.rs", 26, 0),
    ("crates/orchestration/src/domain/plan.rs", 44, 30),
    ("crates/orchestration/src/application/dispatch.rs", 19, 9),
    ("crates/routing/src/domain/tier.rs", 28, 11),
    ("crates/routing/src/application/pick_worker.rs", 154, 12),
    ("crates/routing/src/infrastructure/audit.rs", 84, 1),
    ("crates/session/src/domain/transcript.rs", 5, 3),
    ("crates/session/src/infrastructure/store.rs", 44, 15),
    ("crates/providers/src/domain/cooldown.rs", 10, 4),
    ("crates/providers/src/infrastructure/plan_usage.rs", 56, 2),
    ("crates/turn/src/application/run_turn.rs", 19, 10),
    ("crates/turn/src/domain/report.rs", 14, 10),
    ("crates/gateway/src/interface/server.rs", 122, 18),
    ("crates/gateway/src/application/fingerprint.rs", 372, 4),
    ("crates/gateway/src/domain/request.rs", 35, 23),
    ("crates/catalog/src/domain/models.rs", 71, 6),
    ("crates/catalog/src/infrastructure/registry.rs", 512, 31),
    ("crates/judgment/src/domain/verdict.rs", 215, 4),
    ("crates/judgment/src/application/judge.rs", 26, 1),
    ("crates/tui/src/interface/render.rs", 38, 3),
    ("crates/doctor/src/application/checks.rs", 302, 1),
    ("crates/chat/src/application/send.rs", 116, 2),
    ("crates/tui/src/interface/layout.rs", 63, 25),
    ("crates/tui/src/interface/keys.rs", 59, 34),
    ("crates/shared/src/domain/ids.rs", 71, 11),
    ("scripts/provider_eval.py", 182, 23),
    ("docs/guide.md", 14, 4),
    ("CHANGELOG.md", 88, 1),
];

/// The commits, newest first: hash, title, minutes ago, pushed.
const COMMITS: [(&str, &str, i64, bool); 4] = [
    ("8115fb9c0a1e5d3b7f2a94c6e8d01b3a5c7e9f20", "Start without waiting for the audit log", 7, false),
    ("798a2d5e1b3c4d6f8a0b2c4e6f8091a3b5c7d9e1", "Faster frames, stream parsing, one flat pass", 12, false),
    ("6e9d839f2a4c6e8b0d1f3a5c7e9b1d3f5a7c9e0b", "Fingerprint gateway requests in one pass", 48, true),
    ("58f8fe0a3c5e7a9b1d3f5b7d9f1b3d5f7b9d1f3a", "Read the audit log in one flat pass", 120, true),
];

/// A line of the sample's code.
fn context(old: u32, new: u32, text: &str) -> DiffLine {
    DiffLine { kind: LineKind::Context, old: Some(old), new: Some(new), text: text.into(), no_newline: false }
}

fn added(new: u32, text: &str) -> DiffLine {
    DiffLine { kind: LineKind::Added, old: None, new: Some(new), text: text.into(), no_newline: false }
}

fn removed(old: u32, text: &str) -> DiffLine {
    DiffLine { kind: LineKind::Removed, old: Some(old), new: None, text: text.into(), no_newline: false }
}

/// `permission_rule.rs`, the file the frames open: the hunk the design draws, then the rest of
/// the file's changes in the same style so the counts are the header's (+35 −13).
fn permission_rule() -> FileDiff {
    let mut lines = vec![
        context(68, 68, "    if tool != \"Bash\" {"),
        context(69, 69, "        return false;"),
        context(70, 70, "    }"),
        removed(71, "    let specs: Vec<&str> = rules.iter().filter_map(|r| r.strip_prefix(\"Bash(\")?.strip_suffix(')')).collect();"),
        added(71, "    let specs = || rules.iter().filter_map(|r| r.strip_prefix(\"Bash(\")?.strip_suffix(')'));"),
        context(72, 72, "    let Some(command) = command else { return false };"),
        added(73, "    if specs().next().is_none() {"),
        added(74, "        return false;"),
        added(75, "    }"),
        context(73, 76, "    let Ok(segments) = split_chain(command) else { return false };"),
        removed(74, "    !specs.is_empty()"),
        removed(75, "        && segments.iter().all(|segment| {"),
        removed(76, "            let words: Vec<&str> = segment.iter().map(|w| w.text.as_str()).collect();"),
        removed(77, "            specs.iter().any(|spec| bash_spec_matches(spec, &words))"),
        removed(78, "        })"),
        added(77, "    let mut words: Vec<&str> = Vec::new();"),
        added(78, "    let mut joined = String::new();"),
        added(79, "    segments.iter().all(|segment| {"),
        added(80, "        words.clear();"),
        added(81, "        words.extend(segment.iter().map(|w| w.text.as_str()));"),
        added(82, "        joined.clear();"),
        added(83, "        specs().any(|spec| bash_spec_matches(spec, &words, &mut joined))"),
        added(84, "    })"),
        context(79, 85, "}"),
        context(80, 86, ""),
        context(81, 87, "/// One simple command's words against the part of a `Bash(...)` rule in parentheses."),
        added(88, "/// `joined` caches the words joined by spaces for the wildcard form: empty until a wildcard"),
        added(89, "/// rule first needs it, then reused by the rest of the rules for this command."),
        context(82, 90, "fn bash_spec_matches(spec: &str, words: &[&str], joined: &mut String) -> bool {"),
    ];
    // The file goes on in the same style: the rest of the +35 −13.
    let (mut old, mut new) = (83, 91);
    let (mut adds, mut rems) = (lines.iter().filter(|l| l.kind == LineKind::Added).count() as u32, lines.iter().filter(|l| l.kind == LineKind::Removed).count() as u32);
    while rems < 13 || adds < 35 {
        if rems < 13 {
            lines.push(removed(old, &format!("    let candidate_{old} = words.get({}).copied().unwrap_or_default();", old % 7)));
            old += 1;
            rems += 1;
        }
        if adds < 35 {
            lines.push(added(new, &format!("    let candidate_{new} = words.get({}).copied().unwrap_or_default();", new % 7)));
            new += 1;
            adds += 1;
        }
        if adds < 35 && rems >= 13 {
            lines.push(added(new, &format!("    // rule {new} keeps the shared words")));
            new += 1;
            adds += 1;
        }
    }
    lines.push(context(old, new, "}"));
    FileDiff {
        path: "crates/approval/src/domain/permission_rule.rs".into(),
        change: FileChange::Modified,
        binary: None,
        added: adds,
        removed: rems,
        hunks: vec![Hunk { old_start: 68, new_start: 68, signature: "pub fn allowed_by(rules: &[String], tool: &str, command: Option<&str>) -> bool".into(), lines }],
        cut: false,
    }
}

/// A file of the sample with `added` and `removed` lines of plausible code (a new file has
/// only added lines).
fn synthetic(path: &str, added_lines: u32, removed_lines: u32, new_file: bool) -> FileDiff {
    let stem = path.rsplit('/').next().unwrap_or(path).split('.').next().unwrap_or("item");
    let code = |n: u32| format!("    let {stem}_{n} = step_{n}(&input, {});", n * 3 + 1);
    let mut lines = Vec::new();
    let start = if new_file { 1 } else { 40 };
    let mut new = start;
    let mut old = start;
    if !new_file {
        for n in 0..3 {
            lines.push(context(old, new, &format!("    // {stem} context {n}")));
            old += 1;
            new += 1;
        }
    }
    for n in 0..removed_lines {
        lines.push(removed(old, &code(n + 100)));
        old += 1;
    }
    for n in 0..added_lines {
        lines.push(added(new, &code(n)));
        new += 1;
    }
    if !new_file {
        for n in 0..3 {
            lines.push(context(old, new, &format!("    // {stem} after {n}")));
            old += 1;
            new += 1;
        }
    }
    FileDiff {
        path: path.into(),
        change: if new_file { FileChange::Added } else { FileChange::Modified },
        binary: None,
        added: added_lines,
        removed: removed_lines,
        hunks: vec![Hunk { old_start: if new_file { 0 } else { start }, new_start: start, signature: if new_file { "".into() } else { format!("fn {stem}()").into() }, lines }],
        cut: false,
    }
}

/// The 38 files of C1 in list order.
fn everything() -> Vec<FileDiff> {
    let named = NAMED.iter().map(|&(path, a, r, new)| if path.ends_with("permission_rule.rs") { permission_rule() } else { synthetic(path, a, r, new) });
    let others = OTHERS.iter().map(|&(path, a, r)| synthetic(path, a, r, false));
    named.chain(others).collect()
}

fn file(path: &str) -> FileDiff {
    everything().into_iter().find(|file| file.path == path).unwrap_or_else(|| synthetic(path, 1, 0, false))
}

/// The files of the commit C3 opens: the nine and the first five others.
fn commit_files(index: usize) -> Vec<FileDiff> {
    let all = everything();
    match index {
        1 => all.into_iter().take(NAMED.len() + 5).collect(),
        0 => all.into_iter().skip(NAMED.len() + 5).take(3).collect(),
        2 => all.into_iter().skip(NAMED.len() + 8).take(6).collect(),
        _ => all.into_iter().skip(NAMED.len() + 14).take(4).collect(),
    }
}

fn commits() -> Vec<Commit> {
    COMMITS
        .iter()
        .map(|&(sha, title, minutes, pushed)| Commit { sha: sha.into(), title: title.into(), author: "Claude".into(), at: NOW - minutes * 60, pushed })
        .collect()
}

/// The sheet's branch (C1): 38 files, four commits, three files not committed.
fn sheet_branch() -> Branch {
    Branch {
        name: "claude/project-thread-xh0vka".into(),
        base: "main".into(),
        upstream: Some("origin/claude/project-thread-xh0vka".into()),
        ahead_of_base: 4,
        not_pushed: 2,
        staged: 2,
        not_staged: 1,
        totals: totals_of(&everything()),
        situation: Situation::default(),
    }
}

fn totals_of(files: &[FileDiff]) -> Totals {
    files.iter().fold(Totals::default(), |sum, f| Totals { added: sum.added + f.added, removed: sum.removed + f.removed })
}

/// The branch of a state, or why git can't give one.
fn case_branch(case: Case) -> Result<Branch, GitError> {
    let mut branch = sheet_branch();
    match case {
        Case::Clean => return branch_of(Sample::Nothing),
        Case::NoUpstream => {
            branch.upstream = None;
            branch.not_pushed = branch.ahead_of_base;
        }
        Case::Detached => {
            branch.name = "8115fb9 (detached)".into();
            branch.upstream = None;
            branch.not_pushed = 0;
        }
        Case::NoBase => {
            branch.ahead_of_base = 0;
            branch.not_pushed = 0;
            branch.totals = totals_of(&uncommitted_files());
            branch.situation.base_missing = true;
        }
        Case::Merging => {
            branch.situation.operation = Some(Operation::Merge);
            branch.situation.conflicts = 2;
        }
        Case::Headers => branch.totals = totals_of(&header_files()),
        Case::Huge => branch.totals = Totals { added: 61_240, removed: 18_902 },
        Case::TooBig => branch.totals = totals_of(&too_big_files()),
        Case::GitMissing => return Err(GitError::Missing),
        Case::GitFailed => return Err(GitError::Failed("fatal: bad object HEAD".into())),
        Case::NotGit => return Err(GitError::NotARepository),
        Case::Reading => {}
    }
    Ok(branch)
}

/// The three files not committed in C4.
fn uncommitted_files() -> Vec<FileDiff> {
    ["crates/approval/src/domain/permission_rule.rs", "crates/approval/src/application/perf_tests.rs", "crates/shared/src/domain/json_object.rs"].iter().map(|path| file(path)).collect()
}

/// The file headers of C5: binary, large, renamed, deleted, and an ordinary one.
fn header_files() -> Vec<FileDiff> {
    let mut icon = synthetic("assets/icon-512.png", 0, 0, true);
    icon.hunks.clear();
    icon.binary = Some(Some(188_416));
    let mut moved = synthetic("crates/routing/src/infrastructure/audit_flat.rs", 4, 4, false);
    moved.change = FileChange::Renamed("crates/routing/src/infrastructure/audit_scan.rs".into());
    let mut gone = synthetic("crates/parser/src/legacy_parser.rs", 0, 212, false);
    gone.change = FileChange::Deleted;
    vec![icon, synthetic("Cargo.lock", 1_302, 1_116, false), moved, gone, permission_rule()]
}

/// One file past what the parser keeps: its lines stop short.
fn too_big_files() -> Vec<FileDiff> {
    let mut big = synthetic("data/fixtures/generated.json", 400, 0, true);
    big.added = 48_210;
    big.cut = true;
    vec![big, file("crates/approval/src/interface/server.rs")]
}

fn branch(sample: Sample) -> Result<Branch, GitError> {
    match sample {
        Sample::Case(case) => case_branch(case),
        other => branch_of(other),
    }
}

fn branch_of(sample: Sample) -> Result<Branch, GitError> {
    let upstream = |name: &str| Some(format!("origin/{name}"));
    match sample {
        Sample::Case(_) => Err(GitError::Failed("a state, not a branch".into())),
        Sample::Sheet => Ok(sheet_branch()),
        Sample::Rail => Ok(Branch {
            name: "claude/dark-mode-toggle".into(),
            base: "main".into(),
            upstream: None,
            ahead_of_base: 1,
            not_pushed: 1,
            staged: 1,
            not_staged: 1,
            totals: Totals { added: 20, removed: 2 },
            situation: Situation::default(),
        }),
        Sample::Pushed => Ok(Branch {
            name: "claude/fix-escape".into(),
            base: "main".into(),
            upstream: upstream("claude/fix-escape"),
            ahead_of_base: 2,
            not_pushed: 0,
            staged: 0,
            not_staged: 0,
            totals: Totals { added: 31, removed: 2 },
            situation: Situation::default(),
        }),
        Sample::Nothing => Ok(Branch {
            name: "claude/dark-mode-toggle".into(),
            base: "main".into(),
            upstream: upstream("claude/dark-mode-toggle"),
            ahead_of_base: 0,
            not_pushed: 0,
            staged: 0,
            not_staged: 0,
            totals: Totals::default(),
            situation: Situation::default(),
        }),
        Sample::NotGit => Err(GitError::NotARepository),
        Sample::Agent(name, added, removed) => Ok(Branch {
            name: name.into(),
            base: "main".into(),
            upstream: upstream(name),
            ahead_of_base: 2,
            not_pushed: 0,
            staged: 0,
            not_staged: 0,
            totals: Totals { added, removed },
            situation: Situation::default(),
        }),
    }
}

/// The design's agents in the peek, by the folder each works in: the branch its meta line shows.
const PEEK_BRANCHES: [(&str, &str, u32, u32); 2] = [("jev-router", "claude/uninstall-commands", 31, 2), ("lunagraph", "claude/fix-escape", 12, 4)];

/// The scope a design frame opens at, by name: `all` (C1, C2), `commit` (C3), `uncommitted`
/// (C4), `pushed`, `notpushed`.
pub fn scope(name: &str) -> Option<Scope> {
    match name {
        "all" => Some(Scope::Everything),
        "pushed" => Some(Scope::Pushed),
        "notpushed" => Some(Scope::NotPushed),
        "uncommitted" => Some(Scope::NotCommitted),
        "commit" => Some(Scope::Commit(COMMITS[1].0.into())),
        _ => None,
    }
}

/// What `--changes <name>` opens: the sample git and the scope. Besides the scopes of
/// [`scope`], the names of C5's states: `clean`, `noupstream`, `detached`, `nobase`, `merging`,
/// `headers`, `huge`, `toobig`, `gitmissing`, `gitfailed`, `notgit`, `reading`.
pub fn design(name: &str) -> Option<(Sample, Scope)> {
    let case = match name {
        "clean" => Case::Clean,
        "noupstream" => Case::NoUpstream,
        "detached" => Case::Detached,
        "nobase" => Case::NoBase,
        "merging" => Case::Merging,
        "headers" => Case::Headers,
        "huge" => Case::Huge,
        "toobig" => Case::TooBig,
        "gitmissing" => Case::GitMissing,
        "gitfailed" => Case::GitFailed,
        "notgit" => Case::NotGit,
        "reading" => Case::Reading,
        _ => return scope(name).map(|scope| (Sample::Sheet, scope)),
    };
    Some((Sample::Case(case), Scope::Everything))
}

/// The branch a Chat frame's rail shows, by name: `rail` (one staged, one not, one commit not
/// pushed), `pushed`, `clean` (equal to main), `notgit`.
pub fn sample(name: &str) -> Option<Sample> {
    match name {
        "rail" => Some(Sample::Rail),
        "pushed" => Some(Sample::Pushed),
        "clean" => Some(Sample::Nothing),
        "notgit" => Some(Sample::NotGit),
        _ => None,
    }
}

/// The ports of the agent working in repository `repo` in the design's peek frames, if the
/// design gives it a branch.
pub fn agent_ports(repo: &str, title: &str, provider: &str) -> Option<crate::application::ports::ChangesPorts> {
    let (_, name, added, removed) = PEEK_BRANCHES.iter().find(|(known, ..)| *known == repo)?;
    Some(crate::application::ports::ChangesPorts::new(
        Arc::new(DesignGit::new(Sample::Agent(name, *added, *removed))),
        repo.into(),
        crate::application::ports::SessionLabel { title: title.into(), provider: provider.into() },
        Arc::new(DesignClock),
    ))
}

impl ReadBranch for DesignGit {
    fn branch(&self, _: &Path) -> Result<Branch, GitError> {
        branch(self.sample)
    }

    fn signature(&self, _: &Path) -> u64 {
        1
    }
}

impl ReadChanges for DesignGit {
    fn history(&self, _: &Path) -> Result<History, GitError> {
        let branch = branch(self.sample)?;
        let commits = match self.sample {
            Sample::Sheet | Sample::Case(Case::NoUpstream | Case::Merging | Case::Headers | Case::Huge | Case::TooBig | Case::Reading) => commits(),
            Sample::Case(Case::Detached) => commits().into_iter().take(1).collect(),
            _ => Vec::new(),
        };
        Ok(History { branch, commits })
    }

    fn changes(&self, _: &Path, scope: &Scope) -> Result<ChangeSet, GitError> {
        branch(self.sample)?;
        let case = match self.sample {
            Sample::Sheet => None,
            Sample::Case(case) => Some(case),
            _ => return Ok(ChangeSet::flat(Vec::new())),
        };
        let everything = |case: Option<Case>| match case {
            Some(Case::Clean | Case::GitMissing | Case::GitFailed | Case::NotGit) => ChangeSet::default(),
            Some(Case::NoBase) => ChangeSet::flat(uncommitted_files()),
            Some(Case::Headers) => ChangeSet::flat(header_files()),
            Some(Case::TooBig) => ChangeSet::flat(too_big_files()),
            Some(Case::Huge) => ChangeSet { cut: true, ..ChangeSet::flat(everything()) },
            Some(Case::Reading) => {
                // Git never answers: hold the reader for as long as the frame is up.
                std::thread::sleep(std::time::Duration::from_secs(3600));
                ChangeSet::default()
            }
            _ => ChangeSet::flat(everything()),
        };
        Ok(match scope {
            Scope::Everything => everything(case),
            Scope::Pushed => ChangeSet::flat([commit_files(2), commit_files(3)].concat()),
            Scope::NotPushed => ChangeSet::flat([commit_files(0), commit_files(1)].concat()),
            Scope::NotCommitted => ChangeSet {
                groups: vec![
                    Group { staging: Some(Staging::Staged), files: vec![file("crates/approval/src/domain/permission_rule.rs"), file("crates/approval/src/application/perf_tests.rs")] },
                    Group { staging: Some(Staging::NotStaged), files: vec![file("crates/shared/src/domain/json_object.rs")] },
                ],
                cut: false,
            },
            Scope::Commit(sha) => {
                let at = COMMITS.iter().position(|(full, ..)| *full == &**sha).unwrap_or(1);
                ChangeSet::flat(commit_files(at))
            }
        })
    }

    fn compare_url(&self, _: &Path) -> Option<String> {
        Some("https://github.com/jev/jev-switch/compare/main...claude/project-thread-xh0vka?expand=1".to_owned())
    }
}

/// The design's ports for `sample`: the branch, the session of the frames and the fixed clock,
/// with the frames' viewed marks.
pub fn ports(sample: Sample, folder: &str) -> crate::application::ports::ChangesPorts {
    let folder = if sample == Sample::Case(Case::NotGit) { "~/notes" } else { folder };
    let ports = crate::application::ports::ChangesPorts::new(
        Arc::new(DesignGit::new(sample)),
        folder.into(),
        crate::application::ports::SessionLabel { title: "Speed up jev-code with advanced Rust".into(), provider: "Claude".into() },
        Arc::new(DesignClock),
    );
    if sample == Sample::Sheet {
        if let Ok(mut marks) = ports.marks.lock() {
            *marks = DesignGit::viewed();
        }
    }
    ports
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sheet_branch_has_the_frames_numbers() {
        let files = everything();
        assert_eq!(files.len(), 38);
        let totals = files.iter().fold((0, 0), |sum, f| (sum.0 + f.added, sum.1 + f.removed));
        assert_eq!(totals, (3_084, 344));
        for file in &files {
            let lines_added = file.hunks.iter().flat_map(|h| &h.lines).filter(|l| l.kind == LineKind::Added).count() as u32;
            let lines_removed = file.hunks.iter().flat_map(|h| &h.lines).filter(|l| l.kind == LineKind::Removed).count() as u32;
            assert_eq!((lines_added, lines_removed), (file.added, file.removed), "{}", file.path);
        }
    }

    #[test]
    fn the_commit_and_the_uncommitted_files_are_the_frames() {
        let one = commit_files(1);
        assert_eq!(one.len(), 14);
        assert_eq!(one.iter().fold((0, 0), |sum, f| (sum.0 + f.added, sum.1 + f.removed)), (412, 96));
        let open = DesignGit::new(Sample::Sheet).changes(Path::new("."), &Scope::NotCommitted).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(open.totals(), Totals { added: 173, removed: 13 });
        assert_eq!(open.len(), 3);
    }

    #[test]
    fn eleven_of_thirty_eight_are_viewed() {
        let viewed = DesignGit::viewed();
        let all = everything();
        assert_eq!(all.iter().filter(|f| viewed.is_viewed(f)).count(), 11);
        assert_eq!(commit_files(1).iter().filter(|f| viewed.is_viewed(f)).count(), 4);
    }

    #[test]
    fn a_folder_with_no_repository_is_no_branch() {
        assert_eq!(DesignGit::new(Sample::NotGit).branch(Path::new(".")), Err(GitError::NotARepository));
    }
}
