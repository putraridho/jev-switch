//! What the Branch block says of a session's folder: composed from the branch git reports and
//! whether the folder is one of the session worktrees under `root`.

use std::path::Path;

use super::ports::{GitError, ReadBranch};
use super::worktrees::Worktrees;
use crate::domain::branch::Branch;
use crate::domain::worktree::{Phase, WorktreeView};

/// The view and the facts a merge sheet or the new-session choice needs besides it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Facts {
    /// The block.
    pub view: WorktreeView,
    /// Commits the branch has over the base.
    pub commits: u32,
    /// Files not committed (staged, or not staged).
    pub uncommitted: u32,
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// The block for `folder`, as `shown` (the path the menu prints). `None` when git can't say
/// (it failed, or is missing): the plain block shows the reason instead.
pub fn facts(git: &dyn ReadBranch, worktrees: &dyn Worktrees, folder: &Path, root: &Path, shown: &str) -> Option<Facts> {
    let branch = match git.branch(folder) {
        Ok(branch) => branch,
        Err(GitError::NotARepository) => return Some(no_git(shown)),
        Err(_) => return None,
    };
    Some(of_branch(&branch, worktrees, folder, root, shown))
}

fn no_git(shown: &str) -> Facts {
    Facts { view: WorktreeView { branch: String::new(), base: String::new(), path: shown.to_owned(), added: 0, removed: 0, phase: Phase::NoGit }, commits: 0, uncommitted: 0 }
}

/// The block for a branch already read.
pub fn of_branch(branch: &Branch, worktrees: &dyn Worktrees, folder: &Path, root: &Path, shown: &str) -> Facts {
    let uncommitted = count(branch.staged + branch.not_staged);
    let own = folder.starts_with(root);
    let phase = if own {
        match worktrees.behind(folder) {
            Some(behind) => Phase::Behind { commits: count(branch.ahead_of_base), uncommitted, moved: behind.moved, file: behind.file },
            None => Phase::Working { commits: count(branch.ahead_of_base), unpushed: count(branch.not_pushed), uncommitted },
        }
    } else {
        Phase::Folder { not_staged: count(branch.not_staged + branch.staged), others: 0 }
    };
    Facts {
        view: WorktreeView { branch: branch.name.clone(), base: branch.base.clone(), path: shown.to_owned(), added: branch.totals.added, removed: branch.totals.removed, phase },
        commits: count(branch.ahead_of_base),
        uncommitted,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::worktrees::{Created, Merged, WorktreeError};
    use crate::domain::branch::Situation;
    use crate::domain::changes::Totals;
    use crate::domain::worktree::{Behind, MergeChoice};
    use std::path::PathBuf;

    struct Moved(Option<Behind>);

    impl Worktrees for Moved {
        fn branch_exists(&self, _: &Path, _: &str) -> bool {
            false
        }
        fn create(&self, _: &Path, _: &str, _: &Path, _: bool) -> Result<Created, WorktreeError> {
            Err(WorktreeError::GitMissing)
        }
        fn behind(&self, _: &Path) -> Option<Behind> {
            self.0.clone()
        }
        fn folder_check(&self, _: &Path) -> crate::domain::worktree::FolderCheck {
            crate::domain::worktree::FolderCheck::Clear
        }
        fn merge(&self, _: &Path, _: MergeChoice, _: bool) -> Result<Merged, WorktreeError> {
            Err(WorktreeError::GitMissing)
        }
        fn remove(&self, _: &Path) -> Result<(), WorktreeError> {
            Ok(())
        }
    }

    fn branch() -> Branch {
        Branch {
            name: "feat/x".into(),
            base: "main".into(),
            upstream: None,
            ahead_of_base: 2,
            not_pushed: 2,
            staged: 1,
            not_staged: 1,
            totals: Totals { added: 20, removed: 2 },
            situation: Situation { detached: false, base_missing: false, operation: None, conflicts: 0 },
        }
    }

    #[test]
    fn a_folder_under_the_root_is_a_worktree_and_any_other_is_your_folder() {
        let root = PathBuf::from("/s/worktrees");
        let own = of_branch(&branch(), &Moved(None), Path::new("/s/worktrees/repo/x"), &root, "~/w");
        assert_eq!(own.view.phase, Phase::Working { commits: 2, unpushed: 2, uncommitted: 2 });
        let yours = of_branch(&branch(), &Moved(None), Path::new("/home/r/repo"), &root, "~/repo");
        assert_eq!(yours.view.phase, Phase::Folder { not_staged: 2, others: 0 });
    }

    #[test]
    fn a_base_that_moved_on_shows_the_behind_phase() {
        let root = PathBuf::from("/s/worktrees");
        let moved = Moved(Some(Behind { moved: 3, file: "a.rs".into() }));
        let facts = of_branch(&branch(), &moved, Path::new("/s/worktrees/repo/x"), &root, "~/w");
        assert_eq!(facts.view.phase, Phase::Behind { commits: 2, uncommitted: 2, moved: 3, file: "a.rs".into() });
        assert_eq!((facts.commits, facts.uncommitted), (2, 2));
    }
}
