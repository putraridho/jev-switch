//! The use cases of a session across several repositories: one branch name free in all of
//! them, a worktree in each, a row per repository for the rail, and a merge that checks every
//! repository before it changes any.

use std::path::{Path, PathBuf};

use super::ports::ReadBranch;
use super::worktree_view::{facts, Facts};
use super::worktrees::{new_worktree, Created, Merged, WorktreeError, Worktrees};
use crate::domain::repos::{repo_name, RepoRow, RowPhase};
use crate::domain::worktree::{branch_name, MergeChoice, Phase};

/// One branch name for `title`, free in every repository.
pub fn shared_branch(worktrees: &dyn Worktrees, repos: &[PathBuf], title: &str) -> String {
    branch_name(title, |name| repos.iter().any(|repo| worktrees.branch_exists(repo, name)))
}

/// Makes a worktree on `branch` under `root` for each repository; `bring` brings the first
/// repository's uncommitted files along. On failure the worktrees already made are removed,
/// so nothing is left half made, and the error names the repository.
pub fn create_all(worktrees: &dyn Worktrees, repos: &[PathBuf], branch: &str, root: &Path, bring: bool) -> Result<Vec<Created>, (String, WorktreeError)> {
    let mut made: Vec<Created> = Vec::new();
    for (i, repo) in repos.iter().enumerate() {
        match new_worktree(worktrees, repo, branch, root, bring && i == 0) {
            Ok(created) => made.push(created),
            Err(error) => {
                for created in &made {
                    // Just made with nothing in it but what came along; removing can't lose work
                    // the person made, and a refusal leaves a folder they can see in the menu.
                    let _ = worktrees.remove(&created.path);
                }
                return Err((repo_name(repo), error));
            }
        }
    }
    Ok(made)
}

/// The rail's row for the repository `repo`, whose session folder is `folder` (its worktree, or
/// the repository itself); `None` when git can't say. `exists` is whether the folder is still
/// on disk: a worktree folder that isn't was deleted outside Flashboard.
pub fn row(git: &dyn ReadBranch, worktrees: &dyn Worktrees, repo: &Path, folder: &Path, root: &Path, exists: bool) -> Option<RepoRow> {
    let name = repo_name(repo);
    if !exists && folder.starts_with(root) {
        return Some(RepoRow { name, phase: RowPhase::Gone, added: 0, removed: 0 });
    }
    Some(row_of(name.clone(), facts(git, worktrees, folder, root, &name)?))
}

/// The row for facts already read, named `name`.
pub fn row_of(name: String, facts: Facts) -> RepoRow {
    let phase = match facts.view.phase {
        Phase::NoGit => RowPhase::NoGit,
        Phase::Gone { .. } => RowPhase::Gone,
        Phase::Behind { commits, uncommitted, moved, file } => RowPhase::Behind { commits, uncommitted, moved, file },
        Phase::Folder { .. } => RowPhase::InPlace { uncommitted: facts.uncommitted },
        _ => RowPhase::Working { commits: facts.commits, uncommitted: facts.uncommitted },
    };
    RepoRow { name, phase, added: facts.view.added, removed: facts.view.removed }
}

/// How a merge across repositories ended, one line per repository, in order.
#[derive(Debug, Eq, PartialEq)]
pub enum MergedAll {
    /// Nothing was merged: the first repository whose base moved on needs it brought in.
    Behind(String),
    /// Each repository's outcome. One that failed is as it was; the ones before it merged.
    Each(Vec<(String, Result<Merged, WorktreeError>)>),
}

impl MergedAll {
    /// Whether every repository merged.
    pub fn all_merged(&self) -> bool {
        matches!(self, Self::Each(each) if each.iter().all(|(_, outcome)| outcome.is_ok()))
    }

    /// What to tell the person: nothing when all merged, else which repositories did and didn't.
    pub fn summary(&self) -> Option<String> {
        match self {
            Self::Behind(repo) => Some(format!("Nothing merged: {repo}'s base moved on. Update it first.")),
            Self::Each(each) => {
                let failed: Vec<String> = each.iter().filter_map(|(name, outcome)| outcome.as_ref().err().map(|error| format!("{name}: {error}"))).collect();
                if failed.is_empty() {
                    return None;
                }
                let merged: Vec<&str> = each.iter().filter(|(_, outcome)| outcome.is_ok()).map(|(name, _)| name.as_str()).collect();
                let landed = if merged.is_empty() { "Nothing merged.".to_owned() } else { format!("Merged {}.", merged.join(", ")) };
                Some(format!("{landed} {}", failed.join(" ")))
            }
        }
    }
}

/// Merges every worktree in `ticked` by `choice`. First checks them all: while any base moved
/// on, nothing merges. Then merges in order and stops at the first failure, so the ones after
/// it are untouched and the summary says exactly where it stopped.
pub fn merge_all(worktrees: &dyn Worktrees, ticked: &[PathBuf], choice: MergeChoice, remove: bool) -> MergedAll {
    if choice != MergeChoice::PullRequest {
        if let Some(path) = ticked.iter().find(|path| worktrees.behind(path).is_some()) {
            return MergedAll::Behind(repo_name_of_worktree(path));
        }
    }
    let mut each = Vec::new();
    for path in ticked {
        let outcome = worktrees.merge(path, choice, remove);
        let failed = outcome.is_err();
        each.push((repo_name_of_worktree(path), outcome));
        if failed {
            break;
        }
    }
    MergedAll::Each(each)
}

/// A worktree lives at `<root>/<repo>/<slug>`: its repository's name is its parent folder's.
fn repo_name_of_worktree(path: &Path) -> String {
    path.parent().map_or_else(|| repo_name(path), repo_name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::worktree::Behind;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Fake {
        taken: Vec<(String, String)>,
        fails_in: Option<String>,
        behind_in: Option<String>,
        log: Mutex<Vec<String>>,
    }

    /// The path with `/` between its parts on every system (Windows joins with `\`).
    fn name_of(path: &Path) -> String {
        path.to_string_lossy().replace('\\', "/")
    }

    impl Worktrees for Fake {
        fn branch_exists(&self, repo: &Path, branch: &str) -> bool {
            self.taken.iter().any(|(r, b)| *r == name_of(repo) && b == branch)
        }
        fn create(&self, repo: &Path, branch: &str, path: &Path, bring: bool) -> Result<Created, WorktreeError> {
            if self.fails_in.as_deref() == Some(&*repo_name(repo)) {
                return Err(WorktreeError::Failed("disk full".into()));
            }
            self.log.lock().unwrap().push(format!("create {} bring={bring}", name_of(path)));
            Ok(Created { path: path.to_owned(), branch: branch.into(), base: "main".into(), sha: "abc".into(), note: None })
        }
        fn behind(&self, worktree: &Path) -> Option<Behind> {
            (self.behind_in.as_deref() == Some(&*repo_name_of_worktree(worktree))).then(|| Behind { moved: 2, file: "a.rs".into() })
        }
        fn folder_check(&self, _: &Path) -> crate::domain::worktree::FolderCheck {
            crate::domain::worktree::FolderCheck::Clear
        }
        fn merge(&self, worktree: &Path, _: MergeChoice, _: bool) -> Result<Merged, WorktreeError> {
            if self.fails_in.as_deref() == Some(&*repo_name_of_worktree(worktree)) {
                return Err(WorktreeError::Conflict("a.rs conflicts".into()));
            }
            self.log.lock().unwrap().push(format!("merge {}", name_of(worktree)));
            Ok(Merged::Landed { removed: true })
        }
        fn remove(&self, worktree: &Path) -> Result<(), WorktreeError> {
            self.log.lock().unwrap().push(format!("remove {}", name_of(worktree)));
            Ok(())
        }
    }

    fn repos() -> Vec<PathBuf> {
        vec![PathBuf::from("/src/jev-switch"), PathBuf::from("/src/jev-sync")]
    }

    #[test]
    fn the_branch_name_is_free_in_every_repository() {
        let fake = Fake { taken: vec![("/src/jev-sync".into(), "feat/sync-theme".into())], ..Fake::default() };
        assert_eq!(shared_branch(&fake, &repos(), "Sync the theme"), "feat/sync-theme-2");
    }

    #[test]
    fn every_repository_gets_a_worktree_and_only_the_first_brings_its_files() {
        let fake = Fake::default();
        let made = create_all(&fake, &repos(), "feat/x", Path::new("/w"), true).unwrap();
        assert_eq!(made.iter().map(|c| name_of(&c.path)).collect::<Vec<_>>(), ["/w/jev-switch/feat-x", "/w/jev-sync/feat-x"]);
        assert_eq!(*fake.log.lock().unwrap(), ["create /w/jev-switch/feat-x bring=true", "create /w/jev-sync/feat-x bring=false"]);
    }

    #[test]
    fn a_worktree_that_fails_removes_the_ones_already_made() {
        let fake = Fake { fails_in: Some("jev-sync".into()), ..Fake::default() };
        let (repo, error) = create_all(&fake, &repos(), "feat/x", Path::new("/w"), false).unwrap_err();
        assert_eq!((repo.as_str(), error), ("jev-sync", WorktreeError::Failed("disk full".into())));
        assert_eq!(fake.log.lock().unwrap().last().map(String::as_str), Some("remove /w/jev-switch/feat-x"));
    }

    #[test]
    fn nothing_merges_while_one_base_moved_on_and_a_failure_stops_the_rest() {
        let ticked = vec![PathBuf::from("/w/jev-switch/x"), PathBuf::from("/w/jev-sync/x"), PathBuf::from("/w/notes/x")];
        let behind = Fake { behind_in: Some("jev-sync".into()), ..Fake::default() };
        assert_eq!(merge_all(&behind, &ticked, MergeChoice::Merge, true), MergedAll::Behind("jev-sync".into()));
        assert!(behind.log.lock().unwrap().is_empty(), "nothing merged");

        let fails = Fake { fails_in: Some("jev-sync".into()), ..Fake::default() };
        let merged = merge_all(&fails, &ticked, MergeChoice::Merge, true);
        assert!(!merged.all_merged());
        assert_eq!(merged.summary().as_deref(), Some("Merged jev-switch. jev-sync: a.rs conflicts"));
        assert_eq!(*fails.log.lock().unwrap(), ["merge /w/jev-switch/x"], "notes is untouched");

        let fine = Fake::default();
        let merged = merge_all(&fine, &ticked, MergeChoice::Merge, true);
        assert!(merged.all_merged());
        assert_eq!(merged.summary(), None);
    }
}
