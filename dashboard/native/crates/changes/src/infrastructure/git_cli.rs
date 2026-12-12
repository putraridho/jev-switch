//! The git adapter: runs the `git` command line, read-only, and turns what it prints into the
//! domain's types. Every call blocks on the process, so callers run it off the UI thread.
//!
//! It never takes the index lock (`GIT_OPTIONAL_LOCKS=0`), never fetches and never writes.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::UNIX_EPOCH;

use crate::application::ports::{GitError, History, ReadBranch, ReadChanges};
use crate::domain::branch::{Branch, Operation, Situation};
use crate::domain::changes::{ChangeSet, Group, Staging, Totals};
use crate::domain::commit::{parse_log, LOG_FORMAT};
use crate::domain::diff::{parse_unified, FileDiff, Limits};
use crate::domain::numstat::{complete, parse_numstat};
use crate::domain::remote::compare_url;
use crate::domain::scope::Scope;
use crate::domain::status::Status;

/// What git may print before the sheet stops reading: past it the diff is cut.
pub const MAX_DIFF_BYTES: usize = 16 * 1024 * 1024;
/// How many commits the list reads.
pub const MAX_COMMITS: usize = 200;
/// How many untracked files are shown as new files.
pub const MAX_UNTRACKED: usize = 300;
/// The largest untracked file read for its lines.
pub const MAX_UNTRACKED_BYTES: u64 = 1024 * 1024;
/// git's empty tree: what a repository with no commits is compared to.
const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// The adapter over the `git` command line.
#[derive(Clone, Copy, Debug, Default)]
pub struct GitCli;

struct Captured {
    text: String,
    cut: bool,
}

/// The pathspec of the work: the whole repository but the machine's own files
/// (`domain::worktree::MACHINE_FILES`), which no count, review or merge takes in.
pub(super) fn work_pathspec() -> Vec<String> {
    std::iter::once(":/".to_owned()).chain(crate::domain::worktree::MACHINE_FILES.iter().map(|file| format!(":(top,exclude){file}"))).collect()
}

/// One folder's repository.
pub(super) struct Repo<'a> {
    pub(super) folder: &'a Path,
}

impl Repo<'_> {
    pub(super) fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new("git");
        command
            .arg("-C")
            .arg(self.folder)
            .args(["-c", "core.quotepath=off", "-c", "diff.noprefix=false", "-c", "diff.mnemonicPrefix=false", "-c", "color.ui=never"])
            .args(args)
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("LC_ALL", "C");
        command
    }

    /// The whole output.
    pub(super) fn run(&self, args: &[&str]) -> Result<String, GitError> {
        Ok(self.capture(args, usize::MAX)?.text)
    }

    /// The output up to `cap` bytes (cut at a line end), and whether there was more.
    fn capture(&self, args: &[&str], cap: usize) -> Result<Captured, GitError> {
        let mut child = self
            .command(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| if error.kind() == std::io::ErrorKind::NotFound { GitError::Missing } else { GitError::Failed(error.to_string()) })?;
        let stderr = child.stderr.take();
        let drain = std::thread::spawn(move || {
            let mut text = String::new();
            if let Some(stderr) = stderr {
                let _ = stderr.take(8 * 1024).read_to_string(&mut text);
            }
            text
        });
        let mut bytes = Vec::new();
        if let Some(stdout) = child.stdout.take() {
            let _ = stdout.take(cap.saturating_add(1) as u64).read_to_end(&mut bytes);
        }
        let cut = bytes.len() > cap;
        if cut {
            bytes.truncate(cap);
            if let Some(end) = bytes.iter().rposition(|byte| *byte == b'\n') {
                bytes.truncate(end + 1);
            }
            let _ = child.kill();
        }
        let status = child.wait();
        let stderr = drain.join().unwrap_or_default();
        if !cut && !status.map(|status| status.success()).unwrap_or(false) {
            return Err(failure(&stderr));
        }
        Ok(Captured { text: String::from_utf8_lossy(&bytes).into_owned(), cut })
    }

    /// Did the command succeed (its output is not wanted)?
    pub(super) fn succeeds(&self, args: &[&str]) -> bool {
        self.command(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().map(|status| status.success()).unwrap_or(false)
    }

    pub(super) fn line(&self, args: &[&str]) -> Option<String> {
        self.run(args).ok().map(|text| text.trim().to_owned()).filter(|text| !text.is_empty())
    }

    pub(super) fn status(&self) -> Result<Status, GitError> {
        let pathspec = work_pathspec();
        let mut args = vec!["status", "--porcelain=v2", "--branch", "-z", "--untracked-files=all", "--"];
        args.extend(pathspec.iter().map(String::as_str));
        Ok(Status::parse(&self.run(&args)?))
    }

    /// The default branch: its name and the ref to measure against. A session's own worktree
    /// is measured against the branch it started from (recorded as `branch.<name>.jevbase`
    /// when it was made), so a stale `origin/HEAD` in an old clone can't make thousands of
    /// commits it never made read as its own.
    pub(super) fn base(&self, status: &Status) -> Option<(String, String)> {
        if let Some(started) = status
            .branch()
            .and_then(|branch| self.line(&["config", "--get", &format!("branch.{branch}.jevbase")]))
            .filter(|started| self.succeeds(&["rev-parse", "--verify", "--quiet", &format!("{started}^{{commit}}")]))
        {
            return Some((started.clone(), started));
        }
        if let Some(head) = self.line(&["symbolic-ref", "--quiet", "--short", "refs/remotes/origin/HEAD"]) {
            let name = head.strip_prefix("origin/").unwrap_or(&head).to_owned();
            return Some((name, head));
        }
        for name in ["main", "master", "trunk", "develop"] {
            let remote = format!("origin/{name}");
            if self.succeeds(&["rev-parse", "--verify", "--quiet", &format!("refs/remotes/{remote}")]) {
                return Some((name.to_owned(), remote));
            }
            if self.succeeds(&["rev-parse", "--verify", "--quiet", &format!("refs/heads/{name}")]) {
                return Some((name.to_owned(), name.to_owned()));
            }
        }
        // No default branch to speak of: what the branch follows, or nothing to compare.
        status.upstream.as_ref().map(|upstream| (upstream.rsplit('/').next().unwrap_or(upstream).to_owned(), upstream.clone()))
    }

    /// Where the branch left the base; with no base (`reference` empty), the head itself, so
    /// only what is not committed counts.
    fn merge_base(&self, status: &Status, reference: &str) -> String {
        if status.unborn {
            return EMPTY_TREE.to_owned();
        }
        if reference.is_empty() {
            return "HEAD".to_owned();
        }
        self.line(&["merge-base", "HEAD", reference]).unwrap_or_else(|| EMPTY_TREE.to_owned())
    }

    fn branch(&self) -> Result<Branch, GitError> {
        let status = self.status()?;
        let name = status.branch().map_or_else(|| format!("{} (detached)", match &status.head { crate::domain::status::Head::Detached(short) => short.as_str(), _ => "" }), str::to_owned);
        let base = self.base(&status);
        let base_missing = base.is_none();
        let (base_name, reference) = base.unwrap_or_else(|| ("main".to_owned(), String::new()));
        let merge_base = self.merge_base(&status, &reference);
        let ahead_of_base = if status.unborn || reference.is_empty() {
            0
        } else {
            self.line(&["rev-list", "--count", &format!("{merge_base}..HEAD")]).and_then(|n| n.parse().ok()).unwrap_or(0)
        };
        let not_pushed = if status.upstream.is_some() { status.ahead as usize } else { ahead_of_base };
        let totals = self.totals(&status, &merge_base);
        Ok(Branch {
            name,
            base: base_name,
            upstream: status.upstream.clone(),
            ahead_of_base,
            not_pushed,
            staged: status.staged(),
            not_staged: status.not_staged(),
            totals,
            situation: Situation { detached: status.branch().is_none(), base_missing, operation: operation_open(self.folder), conflicts: status.conflicts() },
        })
    }

    /// Lines added and removed from `from` to the working folder, new files included.
    fn totals(&self, status: &Status, from: &str) -> Totals {
        let mut totals = Totals::default();
        let tracked = self.capture(&["diff", "--numstat", "-z", "--no-ext-diff", "-M", from], MAX_DIFF_BYTES).map(|c| c.text).unwrap_or_default();
        for stat in parse_numstat(&tracked) {
            totals.added += stat.added.unwrap_or(0);
            totals.removed += stat.removed.unwrap_or(0);
        }
        for path in status.untracked().take(MAX_UNTRACKED) {
            if let Some((lines, _)) = read_new_file(&self.folder.join(path)) {
                totals.added += lines.len() as u32;
            }
        }
        totals
    }

    fn history(&self) -> Result<History, GitError> {
        let branch = self.branch()?;
        let status = self.status()?;
        let commits = if status.unborn {
            Vec::new()
        } else {
            let (_, reference) = self.base(&status).unwrap_or_default();
            if reference.is_empty() {
                Vec::new()
            } else {
                let merge_base = self.merge_base(&status, &reference);
                let range = format!("{merge_base}..HEAD");
                let limit = format!("-n{MAX_COMMITS}");
                let log = self.run(&["log", &limit, &format!("--format={LOG_FORMAT}"), &range])?;
                let unpushed = match &status.upstream {
                    Some(upstream) => self.run(&["rev-list", &format!("{upstream}..HEAD")]).unwrap_or_default(),
                    None => self.run(&["rev-list", &range]).unwrap_or_default(),
                };
                let unpushed: Vec<&str> = unpushed.lines().collect();
                parse_log(&log, &unpushed)
            }
        };
        Ok(History { branch, commits })
    }

    /// Reads one diff (`args` after `git`), keeping what the sheet keeps.
    fn diff(&self, args: &[&str]) -> Result<(Vec<FileDiff>, bool), GitError> {
        let mut unified = vec!["diff"];
        unified.extend_from_slice(args);
        self.read_diff(unified, &["diff"], args)
    }

    fn read_diff(&self, unified: Vec<&str>, stat_prefix: &[&str], tail: &[&str]) -> Result<(Vec<FileDiff>, bool), GitError> {
        let mut with_flags = unified.clone();
        with_flags.splice(1..1, ["--no-color", "--no-ext-diff", "-M", "--unified=3"]);
        let captured = self.capture(&with_flags, MAX_DIFF_BYTES)?;
        let mut files = parse_unified(&captured.text, Limits::default());
        let cut = captured.cut || files.iter().any(|file| file.cut);
        if cut {
            let mut stat = stat_prefix.to_vec();
            stat.extend(["--numstat", "-z", "--no-ext-diff", "-M"]);
            stat.extend_from_slice(tail);
            if let Ok(stats) = self.capture(&stat, MAX_DIFF_BYTES) {
                complete(&mut files, &parse_numstat(&stats.text));
            }
        }
        Ok((files, cut))
    }

    /// The files the working folder added that git doesn't track yet, as new files.
    fn untracked(&self, status: &Status) -> Vec<FileDiff> {
        let mut files = Vec::new();
        for path in status.untracked().take(MAX_UNTRACKED) {
            let full = self.folder.join(path);
            let Some((lines, size)) = read_new_file(&full) else { continue };
            let text = new_file_diff(path, &lines, size);
            files.extend(parse_unified(&text, Limits::default()));
        }
        files
    }

    fn changes(&self, scope: &Scope) -> Result<ChangeSet, GitError> {
        let status = self.status()?;
        let reference = self.base(&status).map(|(_, reference)| reference).unwrap_or_default();
        let merge_base = self.merge_base(&status, &reference);
        // The last commit the upstream has: where "pushed" ends and "not pushed" starts.
        let pushed_tip = match &status.upstream {
            Some(upstream) if !status.unborn => self.line(&["merge-base", "HEAD", upstream]).unwrap_or_else(|| merge_base.clone()),
            _ => merge_base.clone(),
        };
        let (groups, cut) = match scope {
            Scope::Everything => {
                let (mut files, cut) = self.diff(&[&merge_base])?;
                files.extend(self.untracked(&status));
                (vec![Group { staging: None, files }], cut)
            }
            Scope::Pushed => {
                let (files, cut) = if status.upstream.is_some() { self.diff(&[&merge_base, &pushed_tip])? } else { (Vec::new(), false) };
                (vec![Group { staging: None, files }], cut)
            }
            Scope::NotPushed => {
                let (files, cut) = if status.unborn { (Vec::new(), false) } else { self.diff(&[&pushed_tip, "HEAD"])? };
                (vec![Group { staging: None, files }], cut)
            }
            Scope::NotCommitted => {
                let (staged, cut_staged) = self.diff(&["--cached"])?;
                let (mut unstaged, cut_unstaged) = self.diff(&[])?;
                unstaged.extend(self.untracked(&status));
                let groups = [(Staging::Staged, staged), (Staging::NotStaged, unstaged)]
                    .into_iter()
                    .filter(|(_, files)| !files.is_empty())
                    .map(|(staging, files)| Group { staging: Some(staging), files })
                    .collect();
                (groups, cut_staged || cut_unstaged)
            }
            Scope::Commit(sha) => {
                if sha.is_empty() || !sha.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                    return Err(GitError::Failed(format!("{sha} is not a commit")));
                }
                let (files, cut) = self.read_diff(vec!["show", "--format=", sha], &["show", "--format="], &[sha])?;
                (vec![Group { staging: None, files }], cut)
            }
        };
        Ok(ChangeSet { groups, cut })
    }
}

/// What git says went wrong, in words.
fn failure(stderr: &str) -> GitError {
    let lower = stderr.to_ascii_lowercase();
    if lower.contains("not a git repository") || lower.contains("cannot change to") || lower.contains("no such file or directory") {
        GitError::NotARepository
    } else {
        GitError::Failed(stderr.lines().next().unwrap_or("git failed").trim().to_owned())
    }
}

/// An untracked file's lines, when it is small text; `None` when it is binary or too big.
/// The second value is its size in bytes.
fn read_new_file(path: &Path) -> Option<(Vec<String>, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_UNTRACKED_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    if bytes.iter().take(8_000).any(|byte| *byte == 0) {
        return None;
    }
    let text = String::from_utf8_lossy(&bytes);
    Some((text.lines().map(str::to_owned).collect(), meta.len()))
}

/// A unified diff that adds a whole file, as git would print it.
fn new_file_diff(path: &str, lines: &[String], size: u64) -> String {
    let _ = size;
    let mut text = format!("diff --git a/{path} b/{path}\nnew file mode 100644\n--- /dev/null\n+++ b/{path}\n");
    if !lines.is_empty() {
        text.push_str(&format!("@@ -0,0 +1,{} @@\n", lines.len()));
        for line in lines {
            text.push('+');
            text.push_str(line);
            text.push('\n');
        }
    }
    text
}

/// A merge or rebase the folder is in the middle of.
fn operation_open(folder: &Path) -> Option<Operation> {
    let dir = git_dir(folder)?;
    if dir.join("MERGE_HEAD").exists() {
        Some(Operation::Merge)
    } else if dir.join("rebase-merge").exists() || dir.join("rebase-apply").exists() {
        Some(Operation::Rebase)
    } else {
        None
    }
}

/// The repository's `.git` folder for `folder` or a parent of it.
fn git_dir(folder: &Path) -> Option<PathBuf> {
    for dir in folder.ancestors() {
        let dot_git = dir.join(".git");
        if dot_git.is_dir() {
            return Some(dot_git);
        }
        if let Ok(pointer) = std::fs::read_to_string(&dot_git) {
            let target = pointer.trim().strip_prefix("gitdir:")?.trim();
            let target = Path::new(target);
            return Some(if target.is_absolute() { target.to_path_buf() } else { dir.join(target) });
        }
    }
    None
}

fn mtime_nanos(path: &Path) -> u128 {
    std::fs::metadata(path).and_then(|meta| meta.modified()).ok().and_then(|time| time.duration_since(UNIX_EPOCH).ok()).map_or(0, |since| since.as_nanos())
}

impl ReadBranch for GitCli {
    fn branch(&self, folder: &Path) -> Result<Branch, GitError> {
        Repo { folder }.branch()
    }

    fn signature(&self, folder: &Path) -> u64 {
        let Some(dir) = git_dir(folder) else { return 0 };
        let mut hasher = DefaultHasher::new();
        for name in ["index", "HEAD", "logs/HEAD", "packed-refs", "MERGE_HEAD"] {
            mtime_nanos(&dir.join(name)).hash(&mut hasher);
        }
        hasher.finish()
    }
}

impl ReadChanges for GitCli {
    fn history(&self, folder: &Path) -> Result<History, GitError> {
        Repo { folder }.history()
    }

    fn changes(&self, folder: &Path, scope: &Scope) -> Result<ChangeSet, GitError> {
        Repo { folder }.changes(scope)
    }

    fn compare_url(&self, folder: &Path) -> Option<String> {
        let repo = Repo { folder };
        let remote = repo.line(&["remote", "get-url", "origin"])?;
        let branch = repo.branch().ok()?;
        if branch.situation.detached {
            return None;
        }
        compare_url(&remote, &branch.base, &branch.name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static NEXT: AtomicU32 = AtomicU32::new(0);

    /// A scratch repository in a temp folder, removed afterwards.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!("changes-test-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("temp dir: {e}"));
            let scratch = Self(dir);
            scratch.git(&["init", "-q", "-b", "main"]);
            scratch.git(&["config", "user.email", "test@example.com"]);
            scratch.git(&["config", "user.name", "Tester"]);
            scratch.git(&["config", "commit.gpgsign", "false"]);
            scratch
        }

        fn git(&self, args: &[&str]) {
            let out = Command::new("git").arg("-C").arg(&self.0).args(args).output().unwrap_or_else(|e| panic!("git: {e}"));
            assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        }

        fn git_line(&self, args: &[&str]) -> String {
            let out = Command::new("git").arg("-C").arg(&self.0).args(args).output().unwrap_or_else(|e| panic!("git: {e}"));
            String::from_utf8_lossy(&out.stdout).trim().to_owned()
        }

        fn write(&self, name: &str, text: &str) {
            let path = self.0.join(name);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).unwrap_or_else(|e| panic!("mkdir: {e}"));
            }
            std::fs::write(path, text).unwrap_or_else(|e| panic!("write: {e}"));
        }

        fn commit(&self, message: &str) {
            self.git(&["add", "-A"]);
            self.git(&["commit", "-q", "-m", message]);
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn files(set: &ChangeSet) -> Vec<(String, u32, u32)> {
        set.files().map(|(_, file)| (file.path.clone(), file.added, file.removed)).collect()
    }

    #[test]
    fn a_session_worktree_counts_from_where_it_started_not_from_a_stale_origin_head() {
        let repo = Scratch::new();
        repo.write("a.txt", "old\n");
        repo.commit("old default");
        repo.git(&["update-ref", "refs/remotes/origin/master", "HEAD"]);
        repo.git(&["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/master"]);
        for n in 0..3 {
            repo.write("a.txt", &format!("later {n}\n"));
            repo.commit(&format!("later {n}"));
        }
        let start = repo.git_line(&["rev-parse", "--abbrev-ref", "HEAD"]);
        repo.git(&["checkout", "-q", "-b", "feat/fade"]);
        repo.git(&["config", "branch.feat/fade.jevbase", &start]);
        repo.write("b.txt", "mine\n");
        repo.commit("mine");

        let branch = GitCli.branch(&repo.0).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(branch.base, start);
        assert_eq!((branch.ahead_of_base, branch.not_pushed), (1, 1), "only the session's own commit");
        assert_eq!(branch.totals, Totals { added: 1, removed: 0 });

        repo.git(&["config", "--unset", "branch.feat/fade.jevbase"]);
        let plain = GitCli.branch(&repo.0).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!((plain.base.as_str(), plain.ahead_of_base), ("master", 4), "a branch not made by a session still uses origin/HEAD");
    }

    #[test]
    fn a_folder_with_no_repository_is_said_so() {
        let dir = std::env::temp_dir().join(format!("changes-nogit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("mkdir: {e}"));
        assert_eq!(GitCli.branch(&dir), Err(GitError::NotARepository));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(GitCli.branch(Path::new("/nonexistent/changes-test")), Err(GitError::NotARepository));
    }

    #[test]
    fn a_branch_with_commits_staged_and_unstaged_files_is_read() {
        let repo = Scratch::new();
        repo.write("src/lib.rs", "one\ntwo\nthree\n");
        repo.write("keep.txt", "keep\n");
        repo.commit("first");
        repo.git(&["checkout", "-q", "-b", "claude/fix"]);
        repo.write("src/lib.rs", "one\nTWO\nthree\nfour\n");
        repo.commit("change lib");
        repo.write("src/new.rs", "fn a() {}\nfn b() {}\n");
        repo.git(&["add", "src/new.rs"]);
        repo.write("keep.txt", "keep\nmore\n");
        repo.write("untracked.txt", "x\ny\nz\n");

        let branch = GitCli.branch(&repo.0).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!((branch.name.as_str(), branch.base.as_str()), ("claude/fix", "main"));
        assert_eq!((branch.ahead_of_base, branch.not_pushed), (1, 1), "no upstream: every commit is not pushed");
        assert_eq!((branch.staged, branch.not_staged), (1, 2));
        // lib.rs: +2 -1, new.rs (staged): +2, keep.txt +1, untracked.txt +3.
        assert_eq!(branch.totals, Totals { added: 8, removed: 1 });

        let history = GitCli.history(&repo.0).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(history.commits.len(), 1);
        assert_eq!(&*history.commits[0].title, "change lib");
        assert_eq!(&*history.commits[0].author, "Tester");
        assert!(!history.commits[0].pushed);
    }

    #[test]
    fn each_scope_reads_its_own_files() {
        let repo = Scratch::new();
        repo.write("a.txt", "a\n");
        repo.commit("base");
        repo.git(&["checkout", "-q", "-b", "feature"]);
        repo.write("a.txt", "a\nb\n");
        repo.commit("edit a");
        repo.write("b.txt", "b\n");
        repo.commit("add b");
        repo.write("c.txt", "c1\nc2\n");
        repo.git(&["add", "c.txt"]);
        repo.write("a.txt", "A\nb\n");

        let everything = GitCli.changes(&repo.0, &Scope::Everything).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(files(&everything), vec![("a.txt".to_owned(), 2, 1), ("b.txt".to_owned(), 1, 0), ("c.txt".to_owned(), 2, 0)]);

        let history = GitCli.history(&repo.0).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(history.commits.len(), 2);
        let newest = Scope::Commit(history.commits[0].sha.clone());
        let one = GitCli.changes(&repo.0, &newest).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(files(&one), vec![("b.txt".to_owned(), 1, 0)]);

        let open = GitCli.changes(&repo.0, &Scope::NotCommitted).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(open.groups.len(), 2);
        assert_eq!(open.groups[0].staging, Some(Staging::Staged));
        assert_eq!(open.groups[0].files[0].path, "c.txt");
        assert_eq!(open.groups[1].staging, Some(Staging::NotStaged));
        assert_eq!((open.groups[1].files[0].path.as_str(), open.groups[1].files[0].added, open.groups[1].files[0].removed), ("a.txt", 1, 1));

        let unpushed = GitCli.changes(&repo.0, &Scope::NotPushed).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(unpushed.len(), 2, "both commits are not pushed, there is no upstream");
        let pushed = GitCli.changes(&repo.0, &Scope::Pushed).unwrap_or_else(|e| panic!("{e:?}"));
        assert!(pushed.is_empty());
    }

    #[test]
    fn an_untracked_file_shows_as_a_new_file_and_a_binary_one_is_skipped() {
        let repo = Scratch::new();
        repo.write("a.txt", "a\n");
        repo.commit("base");
        repo.write("new.txt", "one\ntwo");
        let set = GitCli.changes(&repo.0, &Scope::NotCommitted).unwrap_or_else(|e| panic!("{e:?}"));
        let (staging, file) = set.get(0).unwrap_or_else(|| panic!("a file"));
        assert_eq!(staging, Some(Staging::NotStaged));
        assert_eq!((file.path.as_str(), file.added, file.removed), ("new.txt", 2, 0));
        assert_eq!(file.change, crate::domain::diff::FileChange::Added);
    }

    #[test]
    fn a_rename_and_a_deleted_file_are_read() {
        let repo = Scratch::new();
        repo.write("old name.rs", "fn main() {\n    println!(\"hello world\");\n}\n");
        repo.write("gone.rs", "1\n2\n3\n");
        repo.commit("base");
        repo.git(&["checkout", "-q", "-b", "feature"]);
        repo.git(&["mv", "old name.rs", "new name.rs"]);
        repo.git(&["rm", "-q", "gone.rs"]);
        repo.commit("move and delete");
        let set = GitCli.changes(&repo.0, &Scope::Everything).unwrap_or_else(|e| panic!("{e:?}"));
        let by_path = |path: &str| set.files().map(|(_, f)| f).find(|f| f.path == path).cloned();
        let renamed = by_path("new name.rs").unwrap_or_else(|| panic!("renamed file in {:?}", files(&set)));
        assert_eq!(renamed.change, crate::domain::diff::FileChange::Renamed("old name.rs".into()));
        let gone = by_path("gone.rs").unwrap_or_else(|| panic!("deleted file"));
        assert_eq!((gone.change, gone.removed), (crate::domain::diff::FileChange::Deleted, 3));
    }

    #[test]
    fn a_new_repository_with_no_commits_has_nothing_yet() {
        let repo = Scratch::new();
        repo.write("a.txt", "a\n");
        let branch = GitCli.branch(&repo.0).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!((branch.ahead_of_base, branch.staged, branch.not_staged), (0, 0, 1));
        let set = GitCli.changes(&repo.0, &Scope::Everything).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(files(&set), vec![("a.txt".to_owned(), 1, 0)]);
    }

    #[test]
    fn the_signature_moves_with_the_index_and_head() {
        let repo = Scratch::new();
        repo.write("a.txt", "a\n");
        repo.commit("base");
        let before = GitCli.signature(&repo.0);
        assert_ne!(before, 0);
        assert_eq!(before, GitCli.signature(&repo.0));
        std::thread::sleep(std::time::Duration::from_millis(20));
        repo.write("b.txt", "b\n");
        repo.commit("second");
        assert_ne!(before, GitCli.signature(&repo.0));
        assert_eq!(GitCli.signature(Path::new("/nonexistent")), 0);
    }

    #[test]
    fn an_open_merge_with_a_conflict_is_told() {
        let repo = Scratch::new();
        repo.write("a.txt", "base\n");
        repo.commit("first");
        repo.git(&["checkout", "-q", "-b", "side"]);
        repo.write("a.txt", "side\n");
        repo.commit("side");
        repo.git(&["checkout", "-q", "main"]);
        repo.write("a.txt", "main\n");
        repo.commit("main");
        repo.git(&["checkout", "-q", "side"]);
        let merged = Command::new("git").arg("-C").arg(&repo.0).args(["merge", "main"]).output().unwrap_or_else(|e| panic!("git: {e}"));
        assert!(!merged.status.success(), "the merge must conflict");
        let branch = GitCli.branch(&repo.0).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(branch.situation.operation, Some(Operation::Merge));
        assert_eq!(branch.situation.conflicts, 1);
        assert_eq!(branch.line(), crate::domain::branch::BlockLine::Text("Merge in progress. 1 file has a conflict.".into()));
    }

    #[test]
    fn a_detached_head_is_told_and_gives_no_pull_request() {
        let repo = Scratch::new();
        repo.write("a.txt", "one\n");
        repo.commit("first");
        repo.git(&["checkout", "-q", "--detach"]);
        let branch = GitCli.branch(&repo.0).unwrap_or_else(|e| panic!("{e:?}"));
        assert!(branch.situation.detached);
        assert!(branch.name.ends_with("(detached)"), "{}", branch.name);
        assert_eq!(GitCli.compare_url(&repo.0), None);
    }

    #[test]
    fn with_no_base_only_what_is_not_committed_is_shown() {
        let repo = Scratch::new();
        repo.write("a.txt", "one\n");
        repo.commit("first");
        repo.git(&["checkout", "-q", "-b", "feature"]);
        repo.git(&["branch", "-m", "main", "elsewhere"]);
        repo.write("a.txt", "one\ntwo\n");
        let branch = GitCli.branch(&repo.0).unwrap_or_else(|e| panic!("{e:?}"));
        assert!(branch.situation.base_missing);
        assert_eq!(branch.totals, Totals { added: 1, removed: 0 });
        let set = GitCli.changes(&repo.0, &Scope::Everything).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(files(&set), vec![("a.txt".to_owned(), 1, 0)]);
    }

    #[test]
    fn a_commit_that_is_not_hex_is_refused() {
        let repo = Scratch::new();
        repo.write("a.txt", "a\n");
        repo.commit("base");
        let refused = GitCli.changes(&repo.0, &Scope::Commit("--output=/tmp/x".into()));
        assert!(matches!(refused, Err(GitError::Failed(_))));
    }

    #[test]
    fn a_huge_diff_is_cut_and_the_files_are_still_listed_with_their_counts() {
        let repo = Scratch::new();
        repo.write("a.txt", "a\n");
        repo.commit("base");
        repo.git(&["checkout", "-q", "-b", "feature"]);
        let big: String = (0..30_000).map(|n| format!("line {n}\n")).collect();
        repo.write("big.txt", &big);
        repo.commit("big");
        let set = GitCli.changes(&repo.0, &Scope::Everything).unwrap_or_else(|e| panic!("{e:?}"));
        let (_, file) = set.get(0).unwrap_or_else(|| panic!("a file"));
        assert_eq!(file.added, 30_000);
        assert!(file.cut);
        assert!(file.is_large());
        assert!(set.cut);
    }
}

/// Prints what the adapter reads from the repository in `$CHANGES_REPO`, scope by scope, to
/// compare with `git diff --numstat` by hand: `cargo test -p flashboard-changes --lib
/// live_repo_counts -- --ignored --nocapture`.
#[cfg(test)]
#[test]
#[ignore = "reads the repository in $CHANGES_REPO"]
fn live_repo_counts() {
    let Ok(folder) = std::env::var("CHANGES_REPO") else { return };
    let folder = Path::new(&folder);
    let history = GitCli.history(folder).unwrap_or_else(|e| panic!("{e:?}"));
    println!("branch {} base {} commits {} not_pushed {} staged {} not_staged {} totals {:?}", history.branch.name, history.branch.base, history.branch.ahead_of_base, history.branch.not_pushed, history.branch.staged, history.branch.not_staged, history.branch.totals);
    println!("compare {:?}", GitCli.compare_url(folder));
    let mut scopes = vec![Scope::Everything, Scope::Pushed, Scope::NotPushed, Scope::NotCommitted];
    scopes.extend(history.commits.first().map(|commit| Scope::Commit(commit.sha.clone())));
    for scope in scopes {
        let set = GitCli.changes(folder, &scope).unwrap_or_else(|e| panic!("{e:?}"));
        let totals = set.totals();
        println!("{} files {} +{} -{} cut {}", scope.label(), set.len(), totals.added, totals.removed, set.cut);
    }
}
