//! The worktrees port over the `git` command line (`git worktree add -b`, merge, apply). The
//! engine's workers use the same plumbing (`crates/orchestration/.../git_worktrees.rs`: detached
//! worktrees, a 3-way apply, linked dependencies); this is Flashboard's own copy for a session's
//! branch, since the native app does not depend on the engine crates.
//!
//! Every method that changes your folder first notes where it was (its head, what it had set
//! aside) so a failure puts it back exactly.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use super::git_cli::{GitCli, Repo};
use crate::application::ports::{GitError, ReadChanges};
use crate::application::worktrees::{Created, Merged, WorktreeError, Worktrees};
use crate::domain::worktree::{Behind, MergeChoice};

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
    let mut child = at(folder)
        .command(args)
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
    let result = run(&["read-tree", "HEAD"]).and_then(|_| run(&["add", "-A"])).and_then(|_| run(&["diff", "--cached", "--binary", "--no-ext-diff", "--no-textconv", against]));
    let _ = std::fs::remove_file(&scratch);
    result
}

/// Files not committed in `folder`: changed, staged or new.
fn uncommitted(folder: &Path) -> bool {
    at(folder).run(&["status", "--porcelain"]).map(|out| !out.trim().is_empty()).unwrap_or(true)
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

fn dirty_files(folder: &Path) -> Vec<String> {
    at(folder).run(&["status", "--porcelain", "-z"]).map(|out| out.split('\0').filter(|entry| entry.len() > 3).map(|entry| entry.get(3..).unwrap_or_default().to_owned()).collect()).unwrap_or_default()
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

    /// Puts `main` back as it was: its head, and what it had set aside.
    fn restore(main: &Path, head: &str, set_aside: bool, touched: &[String]) {
        let _ = at(main).run(&["merge", "--abort"]);
        let _ = at(main).run(&["reset", "-q", "--hard", head]);
        if !touched.is_empty() {
            let mut clean = vec!["clean", "-fdq", "--"];
            clean.extend(touched.iter().map(String::as_str));
            let _ = at(main).run(&clean);
        }
        if set_aside {
            let _ = at(main).run(&["stash", "pop", "-q", "--index"]);
        }
    }

    /// Lands the branch (`merge`) and the work not committed in the worktree on the base, in
    /// `main`.
    fn land(main: &Path, worktree: &Path, branch: &str, base: &str, choice: MergeChoice) -> Result<(), WorktreeError> {
        Self::check_folder(main, base)?;
        let head = at(main).line(&["rev-parse", "HEAD"]).ok_or_else(|| WorktreeError::Failed("Your folder has no commit yet.".to_owned()))?;
        // What the worktree has that is not committed, and (for "changes only") everything since the base left.
        let start = if choice == MergeChoice::ChangesOnly { at(worktree).line(&["merge-base", "HEAD", base]).unwrap_or_else(|| "HEAD".to_owned()) } else { "HEAD".to_owned() };
        let patch = patch_of(worktree, &start)?;
        let touched: Vec<String> = at(worktree).run(&["diff", "--name-only", &start]).map(|out| out.lines().map(str::to_owned).collect()).unwrap_or_default();
        let set_aside = uncommitted(main);
        if set_aside {
            at(main).run(&["stash", "push", "-q", "--include-untracked", "-m", "jev: set aside for a merge"]).map_err(failed)?;
        }
        let step = || -> Result<(), WorktreeError> {
            if choice == MergeChoice::Merge && at(main).run(&["merge", "--ff-only", "-q", branch]).is_err() {
                at(main).run(&["merge", "--no-edit", "-q", branch]).map_err(|_| WorktreeError::Conflict(format!("{branch} and {base} change the same lines. Update from {base} first; nothing was changed.")))?;
            }
            if !patch.trim().is_empty() {
                run_with_input(main, &["apply", "--3way", "--whitespace=nowarn", "-"], &patch)?;
                let _ = at(main).run(&["reset", "-q"]);
            }
            Ok(())
        };
        if let Err(error) = step() {
            Self::restore(main, &head, set_aside, &touched);
            return Err(error);
        }
        if set_aside && at(main).run(&["stash", "pop", "-q", "--index"]).is_err() {
            Self::restore(main, &head, true, &touched);
            return Err(WorktreeError::Conflict("The edits set aside in your folder would not go back on top of the merge. Nothing was changed.".to_owned()));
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

    fn merge(&self, worktree: &Path, choice: MergeChoice, remove: bool) -> Result<Merged, WorktreeError> {
        let branch = current_branch(worktree).ok_or_else(|| WorktreeError::Failed("The worktree is not on a branch.".to_owned()))?;
        if choice == MergeChoice::PullRequest {
            at(worktree).run(&["push", "-u", "origin", &branch]).map_err(|error| match error {
                GitError::Failed(why) => WorktreeError::Failed(format!("Could not push {branch}: {why}")),
                other => failed(other),
            })?;
            return Ok(Merged::Pushed { url: GitCli.compare_url(worktree) });
        }
        let main = main_folder(worktree)?;
        let base = base_of(worktree, &branch).or_else(|| current_branch(&main)).unwrap_or_else(|| "main".to_owned());
        Self::land(&main, worktree, &branch, &base, choice)?;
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
        assert!(uncommitted(&s.repo));
    }

    #[test]
    fn installed_packages_are_linked_and_taken_out_again() {
        let s = Scratch::new();
        std::fs::create_dir_all(s.repo.join("node_modules/pkg")).unwrap_or_else(|e| panic!("{e}"));
        let made = s.worktree("feat/deps", false);
        assert!(made.path.join("node_modules/pkg").exists());
        assert!(!uncommitted(&made.path), "links stay out of git");
        GitWorktrees.remove(&made.path).unwrap_or_else(|e| panic!("{e}"));
        assert!(!made.path.exists());
        assert!(s.repo.join("node_modules/pkg").exists(), "your folder's packages stay");
    }

    #[test]
    fn merging_lands_the_commits_and_the_uncommitted_files_and_can_remove_the_worktree() {
        let s = Scratch::new();
        let made = s.worktree("feat/toggle", false);
        s.write(&made.path, "a.txt", "one\ntwo\nthree\nfour\n");
        s.commit(&made.path, "add four");
        s.write(&made.path, "b.txt", "later\n");
        let done = GitWorktrees.merge(&made.path, MergeChoice::Merge, true).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(done, Merged::Landed { removed: true });
        assert_eq!(std::fs::read_to_string(s.repo.join("a.txt")).unwrap_or_default(), "one\ntwo\nthree\nfour\n");
        assert_eq!(std::fs::read_to_string(s.repo.join("b.txt")).unwrap_or_default(), "later\n");
        assert!(s.git(&s.repo, &["log", "--oneline"]).contains("add four"));
        assert!(s.git(&s.repo, &["status", "--porcelain"]).contains("b.txt"), "the file follows as uncommitted");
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

    #[test]
    fn your_edits_in_the_folder_are_set_aside_and_put_back() {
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
