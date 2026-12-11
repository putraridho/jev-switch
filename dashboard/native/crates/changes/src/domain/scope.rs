//! What the sheet looks at: everything on the branch, one commit, or what isn't committed.

use std::sync::Arc;

use super::commit::Commit;

/// A choice of changes to review.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Scope {
    /// Everything the branch changed against its base, with what isn't committed yet.
    Everything,
    /// The commits the upstream has.
    Pushed,
    /// The commits it doesn't have yet.
    NotPushed,
    /// Staged and not staged changes.
    NotCommitted,
    /// One commit, by hash.
    Commit(Arc<str>),
}

impl Scope {
    /// The segments of the scope pill, in order.
    pub const PILLS: [Scope; 4] = [Scope::Everything, Scope::Pushed, Scope::NotPushed, Scope::NotCommitted];

    /// The pill's label.
    pub fn label(&self) -> &'static str {
        match self {
            Scope::Everything | Scope::Commit(_) => "Everything",
            Scope::Pushed => "Pushed",
            Scope::NotPushed => "Not pushed",
            Scope::NotCommitted => "Not committed",
        }
    }

    /// Which pill segment is chosen (none while one commit is).
    pub fn pill(&self) -> Option<usize> {
        Self::PILLS.iter().position(|pill| pill == self)
    }

    /// The commit's hash, when it is one commit.
    pub fn commit(&self) -> Option<&str> {
        match self {
            Scope::Commit(sha) => Some(sha),
            _ => None,
        }
    }

    /// Files group as staged and not staged here, and nowhere else.
    pub fn groups_by_staging(&self) -> bool {
        matches!(self, Scope::NotCommitted)
    }

    /// The next segment of the pill (wrapping); from one commit, the first.
    pub fn cycle(&self) -> Scope {
        let next = self.pill().map_or(0, |at| (at + 1) % Self::PILLS.len());
        Self::PILLS[next].clone()
    }

    /// The scope one commit away: `forward` is the next one down the list (older), else up.
    /// From a scope that is no commit, forward picks the newest commit and back stays.
    pub fn step(&self, commits: &[Commit], forward: bool) -> Scope {
        let at = self.commit().and_then(|sha| commits.iter().position(|c| &*c.sha == sha));
        let next = match (at, forward) {
            (Some(at), true) => (at + 1 < commits.len()).then_some(at + 1),
            (Some(at), false) => at.checked_sub(1),
            (None, true) => (!commits.is_empty()).then_some(0),
            (None, false) => None,
        };
        next.and_then(|at| commits.get(at)).map_or_else(|| self.clone(), |commit| Scope::Commit(Arc::clone(&commit.sha)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commits() -> Vec<Commit> {
        ["aaa", "bbb", "ccc"].iter().map(|sha| Commit { sha: (*sha).into(), title: "t".into(), author: "a".into(), at: 0, pushed: false }).collect()
    }

    #[test]
    fn pills_and_labels() {
        assert_eq!(Scope::Everything.pill(), Some(0));
        assert_eq!(Scope::NotCommitted.pill(), Some(3));
        assert_eq!(Scope::Commit("aaa".into()).pill(), None);
        assert_eq!(Scope::NotPushed.label(), "Not pushed");
        assert!(Scope::NotCommitted.groups_by_staging());
        assert!(!Scope::Everything.groups_by_staging());
    }

    #[test]
    fn the_pill_cycles_and_wraps() {
        assert_eq!(Scope::Everything.cycle(), Scope::Pushed);
        assert_eq!(Scope::NotCommitted.cycle(), Scope::Everything);
        assert_eq!(Scope::Commit("aaa".into()).cycle(), Scope::Everything);
    }

    #[test]
    fn brackets_step_through_the_commits_and_stop_at_the_ends() {
        let commits = commits();
        let first = Scope::Everything.step(&commits, true);
        assert_eq!(first, Scope::Commit("aaa".into()));
        assert_eq!(first.step(&commits, true), Scope::Commit("bbb".into()));
        assert_eq!(Scope::Commit("ccc".into()).step(&commits, true), Scope::Commit("ccc".into()));
        assert_eq!(Scope::Commit("bbb".into()).step(&commits, false), Scope::Commit("aaa".into()));
        assert_eq!(Scope::Commit("aaa".into()).step(&commits, false), Scope::Commit("aaa".into()));
        assert_eq!(Scope::Everything.step(&commits, false), Scope::Everything);
        assert_eq!(Scope::Everything.step(&[], true), Scope::Everything);
    }
}
