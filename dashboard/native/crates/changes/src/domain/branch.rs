//! The branch as the Branch block, the peek link and the sheet's toolbar read it.

use super::changes::Totals;
use super::words;

/// What the git adapter reports about a branch.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Branch {
    /// Its name (the short hash when the folder is on a bare commit).
    pub name: String,
    /// What it is measured against: the default branch, as `main`.
    pub base: String,
    /// The branch it follows, as `origin/claude/fix-escape`, if it follows one.
    pub upstream: Option<String>,
    /// Commits it has over the base.
    pub ahead_of_base: usize,
    /// Commits the upstream doesn't have yet (all of them when it has none).
    pub not_pushed: usize,
    /// Paths with a change in the index.
    pub staged: usize,
    /// Paths with a change only in the working folder, new ones included.
    pub not_staged: usize,
    /// Lines added and removed against the base, not-committed changes included.
    pub totals: Totals,
}

/// A count and what it counts, as the block's second line writes them ("1" "staged").
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Count {
    /// The number.
    pub n: usize,
    /// What it counts.
    pub what: String,
}

/// The block's second line.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BlockLine {
    /// "1 staged · 1 not staged · 1 commit not pushed": the numbers set apart.
    Counts(Vec<Count>),
    /// A sentence.
    Text(String),
}

impl Branch {
    /// The numbers worth showing: staged, not staged, commits not pushed; zeros are left out.
    pub fn counts(&self) -> Vec<Count> {
        let mut counts = Vec::with_capacity(3);
        let mut push = |n: usize, what: String| {
            if n > 0 {
                counts.push(Count { n, what });
            }
        };
        push(self.staged, "staged".to_owned());
        push(self.not_staged, "not staged".to_owned());
        push(self.not_pushed, format!("commit{} not pushed", if self.not_pushed == 1 { "" } else { "s" }));
        counts
    }

    /// Is there anything to review?
    pub fn has_changes(&self) -> bool {
        self.staged + self.not_staged + self.ahead_of_base > 0
    }

    /// The block's second line.
    pub fn line(&self) -> BlockLine {
        let counts = self.counts();
        if !counts.is_empty() {
            return BlockLine::Counts(counts);
        }
        if self.ahead_of_base > 0 {
            return BlockLine::Text(format!("Up to date with origin. {} ahead of {}.", words::commits(self.ahead_of_base), self.base));
        }
        BlockLine::Text(format!("Nothing to review. {}", words::matches_base(&self.name, &self.base)))
    }

    /// "from main", at the end of the block's heading.
    pub fn from_base(&self) -> String {
        format!("from {}", self.base)
    }
}

/// What the Branch block shows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BlockState {
    /// Git is still being read.
    Reading,
    /// A branch.
    Branch(Branch),
    /// The folder is no git repository.
    NotGit {
        /// The folder, as the rail writes it ("~/notes").
        folder: String,
    },
    /// Git could not be read.
    Failed(String),
}

impl BlockState {
    /// The hatched card's title.
    pub const NOT_GIT: &'static str = "Not a git folder";

    /// The hatched card's sentence: "~/notes has no repository, so there are no changes to review."
    pub fn not_git_line(folder: &str) -> String {
        format!("{folder} has no repository, so there are no changes to review.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn branch(staged: usize, not_staged: usize, not_pushed: usize, ahead: usize) -> Branch {
        Branch {
            name: "claude/fix-escape".into(),
            base: "main".into(),
            upstream: Some("origin/claude/fix-escape".into()),
            ahead_of_base: ahead,
            not_pushed,
            staged,
            not_staged,
            totals: Totals { added: 31, removed: 2 },
        }
    }

    #[test]
    fn the_counts_leave_out_zeros_and_pluralise() {
        let counts = branch(1, 1, 1, 3).counts();
        assert_eq!(counts.iter().map(|c| (c.n, c.what.as_str())).collect::<Vec<_>>(), vec![(1, "staged"), (1, "not staged"), (1, "commit not pushed")]);
        let counts = branch(0, 2, 2, 3).counts();
        assert_eq!(counts.iter().map(|c| (c.n, c.what.as_str())).collect::<Vec<_>>(), vec![(2, "not staged"), (2, "commits not pushed")]);
    }

    #[test]
    fn a_pushed_branch_says_it_is_up_to_date() {
        assert_eq!(branch(0, 0, 0, 2).line(), BlockLine::Text("Up to date with origin. 2 commits ahead of main.".into()));
        assert_eq!(branch(0, 0, 0, 1).line(), BlockLine::Text("Up to date with origin. 1 commit ahead of main.".into()));
    }

    #[test]
    fn a_branch_equal_to_its_base_has_nothing_to_review() {
        let clean = branch(0, 0, 0, 0);
        assert!(!clean.has_changes());
        assert_eq!(clean.line(), BlockLine::Text("Nothing to review. claude/fix-escape matches main.".into()));
        assert!(branch(0, 1, 0, 0).has_changes());
        assert_eq!(branch(0, 0, 0, 0).from_base(), "from main");
    }

    #[test]
    fn the_hatched_card_names_the_folder() {
        assert_eq!(BlockState::not_git_line("~/notes"), "~/notes has no repository, so there are no changes to review.");
    }
}
