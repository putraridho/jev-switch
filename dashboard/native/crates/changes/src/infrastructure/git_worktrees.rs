//! The worktrees port over the `git` command line (`git worktree add -b`, merge, apply). The
//! engine's workers use the same plumbing (`crates/orchestration/.../git_worktrees.rs`: detached
//! worktrees, a 3-way apply, linked dependencies); this is Flashboard's own copy for a session's
//! branch, since the native app does not depend on the engine crates.
//!
//! Nothing of yours is set aside: a merge starts only when your folder has no uncommitted edit
//! to a file it changes, so a failure puts back exactly the files it touched, and your other
//! edits are never moved.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use super::git_cli::{GitCli, Repo};
use super::machine_settings;
use crate::application::ports::{GitError, ReadChanges};
use crate::application::worktrees::{Created, Merged, WorktreeError, Worktrees};
use crate::domain::worktree::{is_machine_file, Behind, FolderCheck, MergeChoice};

/// Entries of a `node_modules` that tools write into: left out, so each worktree starts its own.
const WRITTEN_ENTRIES: [&str; 6] = [".cache", ".vite", ".vite-temp", ".vitest", ".eslintcache", ".tmp"];

/// The adapter over the `git` command line.
#[derive(Clone, Copy, Debug, Default)]
pub struct GitWorktrees;

fn failed(error: GitError) -> WorktreeError {
    match error {
        GitError::NotARepository => WorktreeError::NotARepository,
        GitError::Missing => WorktreeError::GitMissing,
        GitError::Failed(why) => WorktreeError::Failed(why),
    }
}

fn at(folder: &Path) -> Repo<'_> {
    Repo { folder }
}

/// Runs git in `folder` with `input` on its standard input.
fn run_with_input(folder: &Path, args: &[&str], input: &str) -> Result<(), WorktreeError> {
    run_with_index(folder, args, input, None)
}

/// The input pipe with an optional scratch index, shared by applying and staging work.
fn run_with_index(folder: &Path, args: &[&str], input: &str, index: Option<&Path>) -> Result<(), WorktreeError> {
    let mut command = at(folder).command(args);
    if let Some(index) = index {
        command.env("GIT_INDEX_FILE", index);
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| WorktreeError::Failed(error.to_string()))?;
    if let Some(mut stdin) = child.stdin.take() {
        // A closed pipe means git already stopped: its status says why.
        let _ = stdin.write_all(input.as_bytes());
    }
    let out = child.wait_with_output().map_err(|error| WorktreeError::Failed(error.to_string()))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(WorktreeError::Conflict(String::from_utf8_lossy(&out.stderr).lines().next().unwrap_or("git could not apply the changes").trim().to_owned()))
    }
}

/// Stage tracked and non-ignored new files by literal NUL-separated paths. Passing negative
/// pathspecs to `git add` can make newer Git reject the deliberately excluded machine file.
/// Enumerate against the same index that will receive the changes, including staged deletions.
fn stage_work(folder: &Path, index: Option<&Path>) -> Result<(), WorktreeError> {
    let mut command = at(folder).command(&["ls-files", "--cached", "--others", "--exclude-standard", "-z"]);
    if let Some(index) = index {
        command.env("GIT_INDEX_FILE", index);
    }
    let out = command.output().map_err(|error| WorktreeError::Failed(error.to_string()))?;
    if !out.status.success() {
        return Err(WorktreeError::Failed(String::from_utf8_lossy(&out.stderr).trim().to_owned()));
    }
    let paths: String = String::from_utf8_lossy(&out.stdout).split('\0')
        .filter(|file| !file.is_empty() && !is_machine_file(file))
        .map(|file| format!(":(top,literal){file}\0")).collect();
    if paths.is_empty() {
        return Ok(());
    }
    run_with_index(folder, &["add", "-A", "--pathspec-from-file=-", "--pathspec-file-nul"], &paths, index)
        .map_err(|error| WorktreeError::Failed(error.to_string()))
}

/// The main working folder of the repository `folder` belongs to (the first of its worktrees).
fn main_folder(folder: &Path) -> Result<PathBuf, WorktreeError> {
    let listing = at(folder).run(&["worktree", "list", "--porcelain"]).map_err(failed)?;
    listing.lines().find_map(|line| line.strip_prefix("worktree ")).map(PathBuf::from).ok_or(WorktreeError::NotARepository)
}

/// The top of the repository `folder` is inside.
pub fn top_of(folder: &Path) -> Option<PathBuf> {
    at(folder).line(&["rev-parse", "--show-toplevel"]).map(PathBuf::from)
}

/// The main working folder of the repository `folder` belongs to, when it is one.
pub fn main_of(folder: &Path) -> Option<PathBuf> {
    main_folder(folder).ok()
}

fn current_branch(folder: &Path) -> Option<String> {
    at(folder).line(&["symbolic-ref", "--quiet", "--short", "HEAD"])
}

/// The base a worktree's branch was made from, kept in git's own config.
fn base_of(worktree: &Path, branch: &str) -> Option<String> {
    at(worktree).line(&["config", "--get", &format!("branch.{branch}.jevbase")])
}

/// Everything not committed in `folder` as one patch against `against`, read through a scratch
/// index so the folder's own index and files are never touched.
fn patch_of(folder: &Path, against: &str) -> Result<String, WorktreeError> {
    let git_dir = at(folder).line(&["rev-parse", "--absolute-git-dir"]).ok_or(WorktreeError::NotARepository)?;
    let scratch = PathBuf::from(git_dir).join("jev-scratch-index");
    let run = |args: &[&str]| -> Result<String, WorktreeError> {
        let out = at(folder).command(args).env("GIT_INDEX_FILE", &scratch).stdin(Stdio::null()).output().map_err(|error| WorktreeError::Failed(error.to_string()))?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        } else {
            Err(WorktreeError::Failed(String::from_utf8_lossy(&out.stderr).lines().next().unwrap_or("git failed").trim().to_owned()))
        }
    };
    let result = run(&["read-tree", "HEAD"]).and_then(|_| stage_work(folder, Some(&scratch)))
        .and_then(|_| run(&["diff", "--cached", "--binary", "--no-ext-diff", "--no-textconv", against]));
    let _ = std::fs::remove_file(&scratch);
    result
}


/// A real `node_modules` in the worktree holding one link per entry of the folder's, so
/// checks run without a fresh install and the links stay out of git (a link to a folder is not
/// matched by `node_modules/`). Best effort; `Some` is a note for the person.
fn link_dependencies(repo: &Path, worktree: &Path) -> Option<String> {
    let source = repo.join("node_modules");
    if !source.is_dir() {
        return None;
    }
    let target = worktree.join("node_modules");
    let linked = std::fs::create_dir_all(&target).is_ok()
        && std::fs::read_dir(&source).is_ok_and(|entries| {
            entries.flatten().filter(|entry| !WRITTEN_ENTRIES.contains(&entry.file_name().to_string_lossy().as_ref())).all(|entry| link(&entry.path(), &target.join(entry.file_name())))
        });
    (!linked).then(|| "Installed packages could not be linked from your folder; run the install in the worktree to check.".to_owned())
}

#[cfg(unix)]
fn link(from: &Path, to: &Path) -> bool {
    std::os::unix::fs::symlink(from, to).is_ok()
}

#[cfg(windows)]
fn link(from: &Path, to: &Path) -> bool {
    if from.is_dir() {
        std::os::windows::fs::symlink_dir(from, to).is_ok()
    } else {
        std::os::windows::fs::symlink_file(from, to).is_ok()
    }
}

/// Takes the links this adapter made back out; a `node_modules` holding anything but links is
/// somebody's install and stays.
fn unlink_dependencies(worktree: &Path) {
    let target = worktree.join("node_modules");
    let Ok(entries) = std::fs::read_dir(&target) else { return };
    let all_links = entries.flatten().all(|entry| entry.file_type().is_ok_and(|kind| kind.is_symlink()));
    if all_links {
        let _ = std::fs::remove_dir_all(&target);
    }
}

/// The files not committed in `folder` (changed, staged or new), from the top of the
/// repository, without the machine's own.
fn dirty_files(folder: &Path) -> Vec<String> {
    let entries = at(folder).run(&["status", "--porcelain", "-z", "--untracked-files=all"]).unwrap_or_default();
    let mut files = Vec::new();
    let mut entries = entries.split('\0');
    while let Some(entry) = entries.next() {
        let (Some(code), Some(file)) = (entry.get(..2), entry.get(3..)) else { continue };
        // A rename or copy is followed by the name it came from, which changes too.
        if code.contains(['R', 'C']) {
            files.extend(entries.next().map(str::to_owned));
        }
        files.push(file.to_owned());
    }
    files.retain(|file| !is_machine_file(file));
    files
}

/// The files the worktree's work changes since its branch left `base`: committed on the branch,
/// and not committed yet (new files too), without the machine's own.
fn work_files(worktree: &Path, base: &str) -> Vec<String> {
    let fork = at(worktree).line(&["merge-base", "HEAD", base]).unwrap_or_else(|| "HEAD".to_owned());
    let mut files: Vec<String> = at(worktree).run(&["diff", "--name-only", "--no-renames", &fork]).map(|out| out.lines().map(str::to_owned).collect()).unwrap_or_default();
    files.extend(at(worktree).run(&["ls-files", "--others", "--exclude-standard"]).map(|out| out.lines().map(str::to_owned).collect::<Vec<_>>()).unwrap_or_default());
    files.retain(|file| !is_machine_file(file));
    files.sort();
    files.dedup();
    files
}

/// Commits what is not committed in the worktree yet (but the machine's own files) on its
/// branch; true when there was something to commit. On failure nothing is staged or committed.
fn commit_work(worktree: &Path, branch: &str) -> Result<bool, WorktreeError> {
    stage_work(worktree, None)?;
    if at(worktree).succeeds(&["diff", "--cached", "--quiet"]) {
        return Ok(false);
    }
    let message = format!("Edits not committed yet in {branch}, committed for the merge");
    at(worktree).run(&["commit", "-q", "-m", &message]).map(|_| true).map_err(|error| {
        let _ = at(worktree).run(&["reset", "-q"]);
        let why = match error {
            GitError::Failed(why) => why,
            other => failed(other).to_string(),
        };
        WorktreeError::Failed(format!("The worktree's uncommitted edits could not be committed for the merge ({why}). Nothing was changed."))
    })
}

/// Takes back the commit [`commit_work`] made: its edits are uncommitted again.
fn uncommit_work(worktree: &Path) {
    let _ = at(worktree).run(&["reset", "-q", "--soft", "HEAD~1"]);
    let _ = at(worktree).run(&["reset", "-q"]);
}

/// Puts `files` of `main` back as its head has them, and removes those its head does not have.
/// Only files that had no uncommitted edits before are passed, so nothing of yours is lost.
fn put_back(main: &Path, files: &[String]) {
    if files.is_empty() {
        return;
    }
    let mut reset = vec!["reset", "-q", "HEAD", "--"];
    reset.extend(files.iter().map(String::as_str));
    let _ = at(main).run(&reset);
    let mut listed = vec!["ls-tree", "-r", "--name-only", "HEAD", "--"];
    listed.extend(files.iter().map(String::as_str));
    let known: Vec<String> = at(main).run(&listed).map(|out| out.lines().map(str::to_owned).collect()).unwrap_or_default();
    if !known.is_empty() {
        let mut checkout = vec!["checkout", "-q", "HEAD", "--"];
        checkout.extend(known.iter().map(String::as_str));
        let _ = at(main).run(&checkout);
    }
    for file in files.iter().filter(|file| !known.contains(file)) {
        let _ = std::fs::remove_file(main.join(file));
    }
}

impl GitWorktrees {
    /// The sheet's checks before anything moves: your folder is on the base, with no merge open.
    fn check_folder(main: &Path, base: &str) -> Result<(), WorktreeError> {
        if let Some(on) = current_branch(main).filter(|on| on != base) {
            return Err(WorktreeError::FolderBusy(format!("Your folder is on {on}, not {base}. Switch it to {base} first; nothing was changed.")));
        }
        let git_dir = at(main).line(&["rev-parse", "--absolute-git-dir"]).map(PathBuf::from).ok_or(WorktreeError::NotARepository)?;
        if ["MERGE_HEAD", "rebase-merge", "rebase-apply", "CHERRY_PICK_HEAD"].iter().any(|marker| git_dir.join(marker).exists()) {
            return Err(WorktreeError::FolderBusy("Your folder is in the middle of a merge or rebase. Finish or abort it first; nothing was changed.".to_owned()));
        }
        Ok(())
    }

    /// Your folder, the worktree's branch and its base, for the worktree `worktree`.
    fn sides(worktree: &Path) -> Result<(PathBuf, String, String), WorktreeError> {
        let branch = current_branch(worktree).ok_or_else(|| WorktreeError::Failed("The worktree is not on a branch.".to_owned()))?;
        let main = main_folder(worktree)?;
        let base = base_of(worktree, &branch).or_else(|| current_branch(&main)).unwrap_or_else(|| "main".to_owned());
        Ok((main, branch, base))
    }

    /// Whether `main` can take the work of `worktree` on `base` now.
    fn check(main: &Path, worktree: &Path, base: &str) -> FolderCheck {
        match Self::check_folder(main, base) {
            Err(error) => FolderCheck::Busy(error.to_string()),
            Ok(()) => FolderCheck::of(&dirty_files(main), &work_files(worktree, base)),
        }
    }

    /// Lands the worktree's work on the base, in `main`: the branch with what was not committed
    /// committed on it (`Merge`), or everything as uncommitted files (`ChangesOnly`).
    fn land(main: &Path, worktree: &Path, branch: &str, base: &str, choice: MergeChoice) -> Result<(), WorktreeError> {
        if let Some(stop) = Self::check(main, worktree, base).stop() {
            return Err(WorktreeError::FolderBusy(stop));
        }
        at(main).line(&["rev-parse", "HEAD"]).ok_or_else(|| WorktreeError::Failed("Your folder has no commit yet.".to_owned()))?;
        if choice == MergeChoice::ChangesOnly {
            let start = at(worktree).line(&["merge-base", "HEAD", base]).unwrap_or_else(|| "HEAD".to_owned());
            let patch = patch_of(worktree, &start)?;
            if patch.trim().is_empty() {
                return Ok(());
            }
            let touched = work_files(worktree, base);
            return run_with_input(main, &["apply", "--3way", "--whitespace=nowarn", "-"], &patch)
                .map(|()| drop(at(main).run(&["reset", "-q"])))
                .inspect_err(|_| put_back(main, &touched));
        }
        let committed = commit_work(worktree, branch)?;
        let conflict = || WorktreeError::Conflict(format!("{branch} and {base} change the same lines. Update from {base} first; nothing was changed."));
        if at(main).run(&["merge", "--ff-only", "-q", branch]).is_err() && at(main).run(&["merge", "--no-edit", "-q", branch]).is_err() {
            let _ = at(main).run(&["merge", "--abort"]);
            if committed {
                uncommit_work(worktree);
            }
            return Err(conflict());
        }
        Ok(())
    }
}

impl Worktrees for GitWorktrees {
    fn branch_exists(&self, repo: &Path, branch: &str) -> bool {
        at(repo).succeeds(&["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")])
    }

    fn create(&self, repo: &Path, branch: &str, path: &Path, bring: bool) -> Result<Created, WorktreeError> {
        let base = current_branch(repo).ok_or_else(|| WorktreeError::Failed("Your folder is not on a branch, so there is nothing to start from.".to_owned()))?;
        let sha = at(repo).line(&["rev-parse", "--short", "HEAD"]).ok_or_else(|| WorktreeError::Failed("Your folder has no commit yet.".to_owned()))?;
        let patch = if bring { patch_of(repo, "HEAD")? } else { String::new() };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| WorktreeError::Failed(format!("Could not make {}: {error}", parent.display())))?;
        }
        at(repo).run(&["worktree", "add", "-q", "-b", branch, &path.to_string_lossy(), "HEAD"]).map_err(failed)?;
        let _ = at(repo).run(&["config", &format!("branch.{branch}.jevbase"), &base]);
        if !patch.trim().is_empty() {
            if let Err(error) = run_with_input(path, &["apply", "--index", "--whitespace=nowarn", "-"], &patch).and_then(|()| at(path).run(&["reset", "-q"]).map(drop).map_err(failed)) {
                let _ = self.remove(path);
                let _ = at(repo).run(&["branch", "-D", branch]);
                return Err(error);
            }
        }
        let note = link_dependencies(repo, path);
        // The rules you allowed in your folder hold in the worktree too.
        machine_settings::carry(repo, path);
        Ok(Created { path: path.to_owned(), branch: branch.to_owned(), base, sha, note })
    }

    fn behind(&self, worktree: &Path) -> Option<Behind> {
        let branch = current_branch(worktree)?;
        let base = base_of(worktree, &branch)?;
        let fork = at(worktree).line(&["merge-base", "HEAD", &base])?;
        let moved: u32 = at(worktree).line(&["rev-list", "--count", &format!("{fork}..{base}")])?.parse().ok()?;
        let theirs = at(worktree).run(&["diff", "--name-only", &fork, &base]).ok()?;
        let ours: Vec<String> = at(worktree).run(&["diff", "--name-only", &fork]).ok()?.lines().map(str::to_owned).collect();
        let file = theirs.lines().find(|file| ours.iter().any(|ours| ours == file))?;
        (moved > 0).then(|| Behind { moved, file: file.to_owned() })
    }

    fn folder_check(&self, worktree: &Path) -> FolderCheck {
        match Self::sides(worktree) {
            Ok((main, _, base)) => Self::check(&main, worktree, &base),
            Err(error) => FolderCheck::Busy(error.to_string()),
        }
    }

    fn merge(&self, worktree: &Path, choice: MergeChoice, remove: bool) -> Result<Merged, WorktreeError> {
        let branch = current_branch(worktree).ok_or_else(|| WorktreeError::Failed("The worktree is not on a branch.".to_owned()))?;
        if choice == MergeChoice::PullRequest {
            at(worktree).run(&["push", "-u", "origin", &branch]).map_err(|error| match error {
                GitError::Failed(why) => WorktreeError::Failed(format!("Could not push {branch}: {why}")),
                other => failed(other),
            })?;
            return Ok(Merged::Pushed { url: GitCli.compare_url(worktree) });
        }
        let (main, branch, base) = Self::sides(worktree)?;
        Self::land(&main, worktree, &branch, &base, choice)?;
        // The rules allowed in the worktree stay with the repository.
        machine_settings::carry(worktree, &main);
        if remove {
            unlink_dependencies(worktree);
            at(&main).run(&["worktree", "remove", "--force", &worktree.to_string_lossy()]).map_err(failed)?;
        }
        Ok(Merged::Landed { removed: remove })
    }

    fn remove(&self, worktree: &Path) -> Result<(), WorktreeError> {
        if !worktree.exists() {
            return Ok(());
        }
        let main = main_folder(worktree)?;
        unlink_dependencies(worktree);
        if !dirty_files(worktree).is_empty() {
            return Err(WorktreeError::Uncommitted);
        }
        // The rules allowed in the worktree stay with the repository; git would refuse the
        // folder while their file is in it.
        machine_settings::carry(worktree, &main);
        machine_settings::clear(worktree);
        at(&main).run(&["worktree", "remove", &worktree.to_string_lossy()]).map(drop).map_err(failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;
    use std::sync::atomic::{AtomicU32, Ordering};

    static NEXT: AtomicU32 = AtomicU32::new(0);

    /// A repository and a folder for its worktrees, in a temp folder removed afterwards.
    struct Scratch {
        root: PathBuf,
        repo: PathBuf,
    }

    impl Scratch {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!("changes-wt-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            let _ = std::fs::remove_dir_all(&root);
            let repo = root.join("repo");
            std::fs::create_dir_all(&repo).unwrap_or_else(|e| panic!("temp dir: {e}"));
            let scratch = Self { root, repo };
            scratch.git(&scratch.repo, &["init", "-q", "-b", "main"]);
            scratch.git(&scratch.repo, &["config", "user.email", "test@example.com"]);
            scratch.git(&scratch.repo, &["config", "user.name", "Tester"]);
            scratch.git(&scratch.repo, &["config", "commit.gpgsign", "false"]);
            // Windows runners check files out with CRLF by default; the tests compare bytes.
            scratch.git(&scratch.repo, &["config", "core.autocrlf", "false"]);
            scratch.write(&scratch.repo, "a.txt", "one\ntwo\nthree\n");
            scratch.write(&scratch.repo, ".gitignore", "node_modules/\n");
            scratch.commit(&scratch.repo, "first");
            scratch
        }

        fn git(&self, folder: &Path, args: &[&str]) -> String {
            let out = Command::new("git").arg("-C").arg(folder).args(args).output().unwrap_or_else(|e| panic!("git: {e}"));
            assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
            String::from_utf8_lossy(&out.stdout).into_owned()
        }

        fn write(&self, folder: &Path, name: &str, text: &str) {
            std::fs::write(folder.join(name), text).unwrap_or_else(|e| panic!("write: {e}"));
        }

        fn commit(&self, folder: &Path, message: &str) {
            self.git(folder, &["add", "-A"]);
            self.git(folder, &["commit", "-q", "-m", message]);
        }

        fn worktree(&self, branch: &str, bring: bool) -> Created {
            GitWorktrees.create(&self.repo, branch, &self.root.join("wt").join("repo").join(branch.replace('/', "-")), bring).unwrap_or_else(|e| panic!("create: {e}"))
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn a_worktree_is_made_on_a_new_branch_from_the_current_one() {
        let s = Scratch::new();
        let made = s.worktree("feat/toggle", false);
        assert_eq!((made.branch.as_str(), made.base.as_str()), ("feat/toggle", "main"));
        assert_eq!(current_branch(&made.path).as_deref(), Some("feat/toggle"));
        assert!(GitWorktrees.branch_exists(&s.repo, "feat/toggle"));
        assert!(!GitWorktrees.branch_exists(&s.repo, "feat/other"));
        assert_eq!(base_of(&made.path, "feat/toggle").as_deref(), Some("main"));
    }

    #[test]
    fn uncommitted_files_come_along_only_when_asked() {
        let s = Scratch::new();
        s.write(&s.repo, "a.txt", "one\ntwo changed\nthree\n");
        s.write(&s.repo, "new.txt", "hello\n");
        let without = s.worktree("feat/plain", false);
        assert_eq!(std::fs::read_to_string(without.path.join("a.txt")).unwrap_or_default(), "one\ntwo\nthree\n");
        assert!(!without.path.join("new.txt").exists());
        let with = s.worktree("feat/along", true);
        assert_eq!(std::fs::read_to_string(with.path.join("a.txt")).unwrap_or_default(), "one\ntwo changed\nthree\n");
        assert_eq!(std::fs::read_to_string(with.path.join("new.txt")).unwrap_or_default(), "hello\n");
        // They stay in the folder too.
        assert!(!dirty_files(&s.repo).is_empty());
    }

    #[test]
    fn installed_packages_are_linked_and_taken_out_again() {
        let s = Scratch::new();
        std::fs::create_dir_all(s.repo.join("node_modules/pkg")).unwrap_or_else(|e| panic!("{e}"));
        let made = s.worktree("feat/deps", false);
        assert!(made.path.join("node_modules/pkg").exists());
        assert!(dirty_files(&made.path).is_empty(), "links stay out of git");
        GitWorktrees.remove(&made.path).unwrap_or_else(|e| panic!("{e}"));
        assert!(!made.path.exists());
        assert!(s.repo.join("node_modules/pkg").exists(), "your folder's packages stay");
    }

    #[test]
    fn merging_commits_the_uncommitted_files_lands_everything_and_can_remove_the_worktree() {
        let s = Scratch::new();
        let made = s.worktree("feat/toggle", false);
        s.write(&made.path, "a.txt", "one\ntwo\nthree\nfour\n");
        s.commit(&made.path, "add four");
        s.write(&made.path, "b.txt", "later\n");
        let done = GitWorktrees.merge(&made.path, MergeChoice::Merge, true).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(done, Merged::Landed { removed: true });
        assert_eq!(std::fs::read_to_string(s.repo.join("a.txt")).unwrap_or_default(), "one\ntwo\nthree\nfour\n");
        assert_eq!(std::fs::read_to_string(s.repo.join("b.txt")).unwrap_or_default(), "later\n");
        let log = s.git(&s.repo, &["log", "--oneline"]);
        assert!(log.contains("add four"));
        assert!(log.contains("Edits not committed yet in feat/toggle"), "the uncommitted file was committed on the branch first: {log}");
        assert!(s.git(&s.repo, &["status", "--porcelain"]).trim().is_empty());
        assert!(!made.path.exists());
        assert!(GitWorktrees.branch_exists(&s.repo, "feat/toggle"), "the branch stays");
    }

    #[test]
    fn bringing_the_changes_only_makes_no_commit() {
        let s = Scratch::new();
        let made = s.worktree("feat/toggle", false);
        s.write(&made.path, "a.txt", "one\ntwo\nthree\nfour\n");
        s.commit(&made.path, "add four");
        let before = s.git(&s.repo, &["rev-parse", "HEAD"]);
        GitWorktrees.merge(&made.path, MergeChoice::ChangesOnly, false).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(s.git(&s.repo, &["rev-parse", "HEAD"]), before);
        assert_eq!(std::fs::read_to_string(s.repo.join("a.txt")).unwrap_or_default(), "one\ntwo\nthree\nfour\n");
        assert!(made.path.exists());
    }

    fn stashes(s: &Scratch) -> String {
        s.git(&s.repo, &["stash", "list"])
    }

    #[test]
    fn merging_twice_lands_the_new_edits_and_sets_nothing_aside() {
        let s = Scratch::new();
        let made = s.worktree("feat/toggle", false);
        s.write(&made.path, "a.txt", "one\ntwo\nthree\nfour\n");
        GitWorktrees.merge(&made.path, MergeChoice::Merge, false).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(GitWorktrees.folder_check(&made.path), FolderCheck::Clear, "the first merge left your folder clean");
        s.write(&made.path, "a.txt", "one\ntwo\nthree\nfour\nfive\n");
        GitWorktrees.merge(&made.path, MergeChoice::Merge, false).unwrap_or_else(|e| panic!("second merge: {e}"));
        assert_eq!(std::fs::read_to_string(s.repo.join("a.txt")).unwrap_or_default(), "one\ntwo\nthree\nfour\nfive\n");
        assert!(s.git(&s.repo, &["status", "--porcelain"]).trim().is_empty());
        assert!(stashes(&s).trim().is_empty());
    }

    #[test]
    fn your_edits_to_a_file_the_merge_changes_stop_it_and_nothing_moves() {
        let s = Scratch::new();
        let made = s.worktree("feat/toggle", false);
        s.write(&made.path, "a.txt", "one\ntwo\nthree\nfour\n");
        GitWorktrees.merge(&made.path, MergeChoice::ChangesOnly, false).unwrap_or_else(|e| panic!("{e}"));
        // Your folder now has those edits uncommitted: bringing them again would clash.
        assert_eq!(GitWorktrees.folder_check(&made.path), FolderCheck::InTheWay(vec!["a.txt".to_owned()]));
        let head = s.git(&s.repo, &["rev-parse", "HEAD"]);
        for choice in [MergeChoice::ChangesOnly, MergeChoice::Merge] {
            let error = GitWorktrees.merge(&made.path, choice, true).err();
            assert!(matches!(&error, Some(WorktreeError::FolderBusy(why)) if why.contains("a.txt")), "{error:?}");
        }
        assert_eq!(s.git(&s.repo, &["rev-parse", "HEAD"]), head);
        assert_eq!(std::fs::read_to_string(s.repo.join("a.txt")).unwrap_or_default(), "one\ntwo\nthree\nfour\n");
        assert!(stashes(&s).trim().is_empty());
        assert!(made.path.exists());
        assert!(!dirty_files(&made.path).is_empty(), "the worktree's edits were not committed by the refused merge");
    }

    #[test]
    fn a_clash_bringing_the_changes_puts_back_only_the_files_it_touched() {
        let s = Scratch::new();
        let made = s.worktree("feat/toggle", false);
        s.write(&made.path, "a.txt", "one\nTWO\nthree\n");
        s.write(&made.path, "new.txt", "new\n");
        s.write(&s.repo, "a.txt", "one\n2\nthree\n");
        s.commit(&s.repo, "main edit");
        s.write(&s.repo, "notes.txt", "mine\n");
        let head = s.git(&s.repo, &["rev-parse", "HEAD"]);
        let error = GitWorktrees.merge(&made.path, MergeChoice::ChangesOnly, false).err();
        assert!(matches!(error, Some(WorktreeError::Conflict(_))), "{error:?}");
        assert_eq!(s.git(&s.repo, &["rev-parse", "HEAD"]), head);
        assert_eq!(std::fs::read_to_string(s.repo.join("a.txt")).unwrap_or_default(), "one\n2\nthree\n");
        assert!(!s.repo.join("new.txt").exists());
        assert_eq!(std::fs::read_to_string(s.repo.join("notes.txt")).unwrap_or_default(), "mine\n", "your other edits stay");
        assert_eq!(s.git(&s.repo, &["status", "--porcelain"]).trim(), "?? notes.txt");
    }

    #[test]
    fn always_allow_rules_go_with_the_session_and_never_land_in_a_merge() {
        let s = Scratch::new();
        std::fs::create_dir_all(s.repo.join(".claude")).unwrap_or_else(|e| panic!("{e}"));
        s.write(&s.repo, ".claude/settings.local.json", r#"{"permissions":{"allow":["Bash(npm test)"]}}"#);
        let made = s.worktree("feat/toggle", false);
        assert!(std::fs::read_to_string(made.path.join(".claude/settings.local.json")).unwrap_or_default().contains("Bash(npm test)"), "a new worktree starts with your folder's rules");
        s.write(&made.path, ".claude/settings.local.json", r#"{"permissions":{"allow":["Bash(npm test)","Bash(npm run lint)"]}}"#);
        s.write(&made.path, "b.txt", "work\n");
        assert_eq!(dirty_files(&made.path), vec!["b.txt".to_owned()], "the rules are not work");
        GitWorktrees.merge(&made.path, MergeChoice::Merge, true).unwrap_or_else(|e| panic!("{e}"));
        let landed = s.git(&s.repo, &["log", "--name-only", "--format=", "-1"]);
        assert!(landed.contains("b.txt") && !landed.contains("settings.local.json"), "{landed}");
        assert!(std::fs::read_to_string(s.repo.join(".claude/settings.local.json")).unwrap_or_default().contains("Bash(npm run lint)"), "the rule allowed in the worktree stays with the repository");
    }

    #[test]
    fn a_worktree_holding_only_its_rules_is_removed_and_the_rules_kept() {
        let s = Scratch::new();
        let made = s.worktree("feat/toggle", false);
        std::fs::create_dir_all(made.path.join(".claude")).unwrap_or_else(|e| panic!("{e}"));
        s.write(&made.path, ".claude/settings.local.json", r#"{"permissions":{"allow":["Bash(make)"]}}"#);
        assert_eq!(GitWorktrees.remove(&made.path), Ok(()));
        assert!(!made.path.exists());
        assert!(std::fs::read_to_string(s.repo.join(".claude/settings.local.json")).unwrap_or_default().contains("Bash(make)"));
    }

    #[test]
    fn your_edits_to_other_files_stay_where_they_are() {
        let s = Scratch::new();
        let made = s.worktree("feat/toggle", false);
        s.write(&made.path, "b.txt", "from the worktree\n");
        s.commit(&made.path, "add b");
        s.write(&s.repo, "a.txt", "one\ntwo\nthree\nmine\n");
        GitWorktrees.merge(&made.path, MergeChoice::Merge, false).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(std::fs::read_to_string(s.repo.join("a.txt")).unwrap_or_default(), "one\ntwo\nthree\nmine\n");
        assert!(s.repo.join("b.txt").exists());
    }

    #[test]
    fn a_conflict_leaves_both_folders_as_they_were() {
        let s = Scratch::new();
        let made = s.worktree("feat/toggle", false);
        s.write(&made.path, "a.txt", "one\nTWO\nthree\n");
        s.commit(&made.path, "worktree edit");
        s.write(&s.repo, "a.txt", "one\n2\nthree\n");
        s.commit(&s.repo, "main edit");
        let head = s.git(&s.repo, &["rev-parse", "HEAD"]);
        let error = GitWorktrees.merge(&made.path, MergeChoice::Merge, true).err();
        assert!(matches!(error, Some(WorktreeError::Conflict(_))), "{error:?}");
        assert_eq!(s.git(&s.repo, &["rev-parse", "HEAD"]), head);
        assert!(s.git(&s.repo, &["status", "--porcelain"]).trim().is_empty());
        assert!(made.path.exists());
        assert_eq!(std::fs::read_to_string(made.path.join("a.txt")).unwrap_or_default(), "one\nTWO\nthree\n");
    }

    #[test]
    fn a_folder_on_another_branch_is_refused() {
        let s = Scratch::new();
        let made = s.worktree("feat/toggle", false);
        s.git(&s.repo, &["checkout", "-q", "-b", "elsewhere"]);
        let error = GitWorktrees.merge(&made.path, MergeChoice::Merge, false).err();
        assert!(matches!(error, Some(WorktreeError::FolderBusy(_))), "{error:?}");
    }

    #[test]
    fn removing_refuses_a_worktree_with_uncommitted_work() {
        let s = Scratch::new();
        let made = s.worktree("feat/toggle", false);
        s.write(&made.path, "scratch.txt", "mine\n");
        assert_eq!(GitWorktrees.remove(&made.path), Err(WorktreeError::Uncommitted));
        assert!(made.path.exists());
        std::fs::remove_file(made.path.join("scratch.txt")).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(GitWorktrees.remove(&made.path), Ok(()));
        assert!(!made.path.exists());
        assert!(GitWorktrees.branch_exists(&s.repo, "feat/toggle"));
    }

    #[test]
    fn behind_names_a_file_both_sides_changed() {
        let s = Scratch::new();
        let made = s.worktree("feat/toggle", false);
        s.write(&made.path, "a.txt", "one\ntwo\nthree\nfour\n");
        s.commit(&made.path, "add four");
        assert_eq!(GitWorktrees.behind(&made.path), None);
        s.write(&s.repo, "other.txt", "x\n");
        s.commit(&s.repo, "elsewhere");
        assert_eq!(GitWorktrees.behind(&made.path), None, "no shared file");
        s.write(&s.repo, "a.txt", "zero\none\ntwo\nthree\n");
        s.commit(&s.repo, "touches a");
        assert_eq!(GitWorktrees.behind(&made.path), Some(Behind { moved: 2, file: "a.txt".to_owned() }));
    }
}
