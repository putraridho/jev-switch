//! The use cases: what the Branch block shows, and what the sheet loads for a scope.

use std::path::Path;

use super::ports::{Git, GitError, History, ReadBranch, ReadChanges};
use crate::domain::branch::BlockState;
use crate::domain::changes::ChangeSet;
use crate::domain::scope::Scope;

/// The Branch block's state for `folder`: the branch, "not a git folder", or why git failed.
/// `shown` is the folder as the rail writes it.
pub fn block(git: &dyn ReadBranch, folder: &Path, shown: &str) -> BlockState {
    match git.branch(folder) {
        Ok(branch) => BlockState::Branch(branch),
        Err(GitError::NotARepository) => BlockState::NotGit { folder: shown.to_owned() },
        Err(GitError::Missing) => BlockState::Missing,
        Err(GitError::Failed(why)) => BlockState::Failed(why),
    }
}

/// What the sheet shows once git has been read.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Review {
    /// The branch and its commits.
    pub history: History,
    /// What the scope changed.
    pub changes: ChangeSet,
    /// Where a pull request is opened, when the remote is known.
    pub compare_url: Option<String>,
}

/// Reads the branch, its commits and the files `scope` changed.
pub fn review(git: &dyn Git, folder: &Path, scope: &Scope) -> Result<Review, GitError> {
    let history = git.history(folder)?;
    let changes = git.changes(folder, scope)?;
    let compare_url = git.compare_url(folder);
    Ok(Review { history, changes, compare_url })
}

/// Reads only what a new scope changed (the branch and commits are already known).
pub fn rescope(git: &dyn ReadChanges, folder: &Path, scope: &Scope) -> Result<ChangeSet, GitError> {
    git.changes(folder, scope)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::ports::ReadBranch;
    use crate::domain::branch::Branch;
    use crate::domain::changes::Totals;

    struct Fake(Result<Branch, GitError>);

    impl ReadBranch for Fake {
        fn branch(&self, _: &Path) -> Result<Branch, GitError> {
            self.0.clone()
        }

        fn signature(&self, _: &Path) -> u64 {
            0
        }
    }

    fn branch() -> Branch {
        Branch { name: "b".into(), base: "main".into(), upstream: None, ahead_of_base: 1, not_pushed: 1, staged: 0, not_staged: 0, totals: Totals::default(), situation: Default::default() }
    }

    #[test]
    fn the_block_maps_each_answer_to_a_state() {
        let folder = Path::new("/x");
        assert_eq!(block(&Fake(Ok(branch())), folder, "~/x"), BlockState::Branch(branch()));
        assert_eq!(block(&Fake(Err(GitError::NotARepository)), folder, "~/notes"), BlockState::NotGit { folder: "~/notes".into() });
        assert_eq!(block(&Fake(Err(GitError::Failed("no git".into()))), folder, "~/x"), BlockState::Failed("no git".into()));
    }
}
