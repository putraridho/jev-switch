//! Viewed marks: which files the reviewer has read. A mark belongs to a session and holds only
//! while the file's diff is the one that was read.

use std::collections::HashMap;

use super::diff::FileDiff;

/// The files marked viewed, each with the fingerprint of the diff that was read.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Viewed {
    marks: HashMap<String, u64>,
}

impl Viewed {
    /// Is `file` marked, and unchanged since?
    pub fn is_viewed(&self, file: &FileDiff) -> bool {
        self.marks.get(&file.path) == Some(&file.fingerprint())
    }

    /// Marks `file` viewed as it is now.
    pub fn mark(&mut self, file: &FileDiff) {
        self.marks.insert(file.path.clone(), file.fingerprint());
    }

    /// Takes the mark off.
    pub fn unmark(&mut self, file: &FileDiff) {
        self.marks.remove(&file.path);
    }

    /// Marks it if it is not, takes it off if it is; returns whether it is viewed now.
    pub fn toggle(&mut self, file: &FileDiff) -> bool {
        if self.is_viewed(file) {
            self.unmark(file);
            false
        } else {
            self.mark(file);
            true
        }
    }
}

/// The toolbar's dots: at most ten, filled by the share viewed.
pub const MAX_DOTS: usize = 10;

/// How many dots to draw for `total` files and how many of them are filled for `viewed`.
pub fn dots(viewed: usize, total: usize) -> (usize, usize) {
    let drawn = total.min(MAX_DOTS);
    if total == 0 {
        return (0, 0);
    }
    let filled = (viewed * drawn + total / 2) / total;
    (drawn, filled.min(drawn))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::diff::{FileChange, Hunk};

    fn file(text: &str) -> FileDiff {
        FileDiff { path: "a.rs".into(), change: FileChange::Modified, binary: None, added: 1, removed: 0, hunks: vec![Hunk { old_start: 1, new_start: 1, signature: "".into(), lines: vec![crate::domain::diff::DiffLine { kind: crate::domain::diff::LineKind::Added, old: None, new: Some(1), text: text.into(), no_newline: false }] }], cut: false }
    }

    #[test]
    fn a_file_changed_again_goes_back_to_hollow() {
        let mut viewed = Viewed::default();
        let before = file("one");
        assert!(!viewed.is_viewed(&before));
        assert!(viewed.toggle(&before));
        assert!(viewed.is_viewed(&before));
        assert!(!viewed.is_viewed(&file("two")));
        assert!(!viewed.toggle(&before));
        assert!(!viewed.is_viewed(&before));
    }

    #[test]
    fn the_dots_follow_the_design() {
        assert_eq!(dots(11, 38), (10, 3));
        assert_eq!(dots(4, 14), (10, 3));
        assert_eq!(dots(1, 3), (3, 1));
        assert_eq!(dots(0, 0), (0, 0));
        assert_eq!(dots(38, 38), (10, 10));
        assert_eq!(dots(1, 38), (10, 0));
    }
}
