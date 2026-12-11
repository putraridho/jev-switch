//! `git diff --numstat -z`: the counts of every file, cheap even when the diff itself is too
//! big to keep.

use super::diff::{FileChange, FileDiff};

/// One file's counts.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Stat {
    /// The path after the change.
    pub path: String,
    /// The path before it, when the file moved.
    pub from: Option<String>,
    /// Lines added; `None` for a binary file.
    pub added: Option<u32>,
    /// Lines removed; `None` for a binary file.
    pub removed: Option<u32>,
}

/// Reads `--numstat -z` output: `added TAB removed TAB path NUL`, and for a rename
/// `added TAB removed TAB NUL old NUL new NUL`.
pub fn parse_numstat(text: &str) -> Vec<Stat> {
    let mut stats = Vec::new();
    let mut fields = text.split('\0');
    while let Some(head) = fields.next() {
        let mut parts = head.splitn(3, '\t');
        let (Some(added), Some(removed), Some(path)) = (parts.next(), parts.next(), parts.next()) else { continue };
        let count = |text: &str| text.parse::<u32>().ok();
        if path.is_empty() {
            let (Some(from), Some(to)) = (fields.next(), fields.next()) else { break };
            stats.push(Stat { path: to.to_owned(), from: Some(from.to_owned()), added: count(added), removed: count(removed) });
        } else {
            stats.push(Stat { path: path.to_owned(), from: None, added: count(added), removed: count(removed) });
        }
    }
    stats
}

/// Fills in what a cut diff dropped: the counts of a file whose lines were cut short, and a
/// stub (counts only, no hunks) for every file the parser never reached.
pub fn complete(files: &mut Vec<FileDiff>, stats: &[Stat]) {
    for stat in stats {
        match files.iter_mut().find(|file| file.path == stat.path) {
            Some(file) if file.cut => {
                file.added = stat.added.unwrap_or(file.added);
                file.removed = stat.removed.unwrap_or(file.removed);
            }
            Some(_) => {}
            None => files.push(FileDiff {
                path: stat.path.clone(),
                change: stat.from.clone().map_or(FileChange::Modified, FileChange::Renamed),
                binary: stat.added.is_none().then_some(None),
                added: stat.added.unwrap_or(0),
                removed: stat.removed.unwrap_or(0),
                hunks: Vec::new(),
                cut: stat.added.is_some(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_binary_and_renamed_files_are_read() {
        let text = "3\t1\tsrc/a.rs\0-\t-\ticon.png\x000\t4\t\0old name.rs\0new name.rs\0";
        let stats = parse_numstat(text);
        assert_eq!(stats.len(), 3);
        assert_eq!(stats[0], Stat { path: "src/a.rs".into(), from: None, added: Some(3), removed: Some(1) });
        assert_eq!((stats[1].added, stats[1].removed), (None, None));
        assert_eq!(stats[2], Stat { path: "new name.rs".into(), from: Some("old name.rs".into()), added: Some(0), removed: Some(4) });
    }

    #[test]
    fn a_cut_diff_is_completed_from_the_counts() {
        let mut files = vec![FileDiff { path: "big.rs".into(), change: FileChange::Modified, binary: None, added: 10, removed: 0, hunks: Vec::new(), cut: true }];
        let stats = parse_numstat("5000\t7\tbig.rs\0-\t-\tlogo.png\0");
        complete(&mut files, &stats);
        assert_eq!((files[0].added, files[0].removed), (5000, 7));
        assert_eq!(files[1].path, "logo.png");
        assert_eq!(files[1].binary, Some(None));
        assert!(!files[1].cut);
    }

    #[test]
    fn nothing_is_nothing() {
        assert!(parse_numstat("").is_empty());
    }
}
