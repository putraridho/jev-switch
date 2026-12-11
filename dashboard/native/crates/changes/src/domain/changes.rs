//! The files a scope changed, grouped as the sheet's list shows them.

use super::diff::FileDiff;

/// Where a not-committed file stands.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Staging {
    /// In the index.
    Staged,
    /// Only in the working folder.
    NotStaged,
}

impl Staging {
    /// The list's heading.
    pub fn heading(self) -> &'static str {
        match self {
            Staging::Staged => "Staged",
            Staging::NotStaged => "Not staged",
        }
    }

    /// The word in a file header's meta.
    pub fn word(self) -> &'static str {
        match self {
            Staging::Staged => "staged",
            Staging::NotStaged => "not staged",
        }
    }
}

/// Files under one heading (or none).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Group {
    /// The heading, for a not-committed scope.
    pub staging: Option<Staging>,
    /// The files, in the order the list shows them.
    pub files: Vec<FileDiff>,
}

/// What a scope changed.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ChangeSet {
    /// The groups; one without a heading for every scope but "not committed".
    pub groups: Vec<Group>,
    /// Git printed more than the sheet keeps: the rest of the diff is left out.
    pub cut: bool,
}

impl ChangeSet {
    /// One group, no heading.
    pub fn flat(files: Vec<FileDiff>) -> Self {
        Self { groups: vec![Group { staging: None, files }], cut: false }
    }

    /// Every file in list order.
    pub fn files(&self) -> impl Iterator<Item = (Option<Staging>, &FileDiff)> {
        self.groups.iter().flat_map(|group| group.files.iter().map(|file| (group.staging, file)))
    }

    /// How many files.
    pub fn len(&self) -> usize {
        self.groups.iter().map(|group| group.files.len()).sum()
    }

    /// Nothing changed.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The file at `index` in list order, with where it stands.
    pub fn get(&self, mut index: usize) -> Option<(Option<Staging>, &FileDiff)> {
        for group in &self.groups {
            if index < group.files.len() {
                return group.files.get(index).map(|file| (group.staging, file));
            }
            index -= group.files.len();
        }
        None
    }

    /// Lines added and removed across the files.
    pub fn totals(&self) -> Totals {
        self.files().fold(Totals::default(), |sum, (_, file)| Totals { added: sum.added + file.added, removed: sum.removed + file.removed })
    }
}

/// Lines added and removed.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Totals {
    /// Added.
    pub added: u32,
    /// Removed.
    pub removed: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::diff::FileChange;

    pub(crate) fn file(path: &str, added: u32, removed: u32) -> FileDiff {
        FileDiff { path: path.into(), change: FileChange::Modified, binary: None, added, removed, hunks: Vec::new(), cut: false }
    }

    #[test]
    fn files_keep_list_order_across_groups_and_totals_add_up() {
        let set = ChangeSet {
            groups: vec![
                Group { staging: Some(Staging::Staged), files: vec![file("a", 35, 13), file("b", 85, 0)] },
                Group { staging: Some(Staging::NotStaged), files: vec![file("c", 53, 0)] },
            ],
            cut: false,
        };
        assert_eq!(set.len(), 3);
        assert_eq!(set.totals(), Totals { added: 173, removed: 13 });
        assert_eq!(set.get(2).map(|(staging, file)| (staging, file.path.as_str())), Some((Some(Staging::NotStaged), "c")));
        assert!(set.get(3).is_none());
        assert!(ChangeSet::default().is_empty());
    }
}
