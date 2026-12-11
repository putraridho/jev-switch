//! Every sentence the user reads in the sheet, the Branch block and the peek link, so the
//! views only place them.

use super::commit::Commit;
use super::diff::{FileChange, FileDiff};

/// `3084` as "3,084".
pub fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// "1 file", "38 files".
pub fn files(n: usize) -> String {
    format!("{} file{}", grouped(n as u64), if n == 1 { "" } else { "s" })
}

/// "1 commit", "4 commits".
pub fn commits(n: usize) -> String {
    format!("{n} commit{}", if n == 1 { "" } else { "s" })
}

/// "+3,084".
pub fn plus(n: u32) -> String {
    format!("+{}", grouped(u64::from(n)))
}

/// "−344" (a true minus sign).
pub fn minus(n: u32) -> String {
    format!("−{}", grouped(u64::from(n)))
}

/// "11 of 38 viewed".
pub fn viewed(viewed: usize, total: usize) -> String {
    format!("{viewed} of {total} viewed")
}

/// "67 unchanged lines".
pub fn unchanged(lines: u32) -> String {
    format!("{lines} unchanged line{}", if lines == 1 { "" } else { "s" })
}

/// "7m ago", from seconds since 1970 (`now` is passed in).
pub fn ago(now: i64, then: i64) -> String {
    let seconds = (now - then).max(0);
    let (n, unit) = match seconds {
        0..=44 => return "just now".to_owned(),
        45..=3_599 => ((seconds + 30) / 60, "m"),
        3_600..=86_399 => (seconds / 3_600, "h"),
        86_400..=1_209_599 => (seconds / 86_400, "d"),
        1_209_600..=5_183_999 => (seconds / 604_800, "w"),
        5_184_000..=31_535_999 => (seconds / 2_592_000, "mo"),
        _ => (seconds / 31_536_000, "y"),
    };
    format!("{n}{unit} ago")
}

/// A commit's second line in the list: "8115fb9 · Claude · 7m ago · not pushed".
pub fn commit_meta(commit: &Commit, now: i64) -> String {
    let mut meta = format!("{} · {} · {}", commit.short(), commit.author, ago(now, commit.at));
    if !commit.pushed {
        meta.push_str(" · not pushed");
    }
    meta
}

/// What "All changes" says under its name: "4 commits and 3 files not committed".
pub fn all_changes_meta(commit_count: usize, uncommitted_files: usize) -> String {
    match (commit_count, uncommitted_files) {
        (0, 0) => "Nothing changed yet".to_owned(),
        (n, 0) => commits(n),
        (0, k) => format!("{} not committed", files(k)),
        (n, k) => format!("{} and {} not committed", commits(n), files(k)),
    }
}

/// What "Not committed" says under its name: "2 staged · 1 not staged".
pub fn uncommitted_meta(staged: usize, not_staged: usize) -> String {
    match (staged, not_staged) {
        (0, 0) => "Nothing".to_owned(),
        (s, 0) => format!("{s} staged"),
        (0, n) => format!("{n} not staged"),
        (s, n) => format!("{s} staged · {n} not staged"),
    }
}

/// The commits heading's note: "2 not pushed" (nothing when all are).
pub fn not_pushed_note(n: usize) -> String {
    if n == 0 {
        String::new()
    } else {
        format!("{n} not pushed")
    }
}

/// A file header's meta, after its folders: "crates/approval/src/application · new · staged".
pub fn header_meta(file: &FileDiff, staging: Option<&str>) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !file.dir().is_empty() {
        parts.push(file.dir().to_owned());
    }
    match (&file.change, &file.binary) {
        (_, Some(size)) => {
            parts.push("binary".to_owned());
            if let Some(bytes) = size {
                parts.push(size_in_words(*bytes));
            }
            parts.push("not shown".to_owned());
        }
        (FileChange::Added, None) => parts.push("new".to_owned()),
        (FileChange::Deleted, None) => parts.push("deleted".to_owned()),
        (FileChange::Renamed(_), None) => parts.push("renamed".to_owned()),
        (FileChange::Modified, None) => {}
    }
    if file.cut {
        parts.push("cut short".to_owned());
    }
    parts.extend(staging.map(str::to_owned));
    parts.join(" · ")
}

/// A large file's header meta: "2,418 lines changed · collapsed".
pub fn large_meta(file: &FileDiff) -> String {
    format!("{} lines changed · collapsed", grouped(u64::from(file.changed())))
}

/// "184 KB".
pub fn size_in_words(bytes: u64) -> String {
    match bytes {
        0..=1_023 => format!("{bytes} B"),
        1_024..=1_048_575 => format!("{} KB", (bytes + 512) / 1_024),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

/// What happened to a file, in a word: "new", "renamed", "deleted", or nothing for an edit.
pub fn change_tag(file: &FileDiff) -> &'static str {
    match &file.change {
        FileChange::Added => "new",
        FileChange::Deleted => "deleted",
        FileChange::Renamed(_) => "renamed",
        FileChange::Modified => "",
    }
}

/// The tag after a file's name in the list: [`change_tag`], or "binary".
pub fn list_tag(file: &FileDiff) -> &'static str {
    match (change_tag(file), &file.binary) {
        ("", Some(_)) => "binary",
        (tag, _) => tag,
    }
}

/// The empty sheet's title.
pub const NOTHING_CHANGED: &str = "Nothing changed yet";

/// Under it: "claude/dark-mode-toggle matches main."
pub fn matches_base(branch: &str, base: &str) -> String {
    format!("{branch} matches {base}.")
}

/// The card's title when there is no git program.
pub const GIT_MISSING: &str = "Git is not installed";

/// Under it.
pub const GIT_MISSING_LINE: &str = "Install git, then the changes of a session's folder can be reviewed here.";

/// The card's title when git failed.
pub const GIT_FAILED: &str = "Git could not be read";

/// The sheet while git is read.
pub const READING: &str = "Reading changes on the branch. Files appear as they're read.";

/// Nothing in the scope the sheet looks at.
pub fn nothing_in_scope(scope_label: &str) -> String {
    format!("Nothing under {scope_label}.")
}

/// A cut diff: what the sheet says when git printed more than it keeps.
pub const CUT_NOTICE: &str = "This diff is bigger than the sheet reads, so the rest is left out. The files are listed with their counts.";

/// Under the header of one file the parser stopped reading: too many lines to show.
pub const FILE_TOO_BIG: &str = "This file is too big to show here. The header has its counts; open it in your editor to read it.";

/// A merge or rebase is open: "Merge in progress. 2 files have conflicts."
pub fn operation_open(operation: super::branch::Operation, conflicts: usize) -> String {
    let left = match conflicts {
        0 => "No conflicts are left.".to_owned(),
        1 => "1 file has a conflict.".to_owned(),
        n => format!("{n} files have conflicts."),
    };
    format!("{} in progress. {left}", operation.word())
}

/// The folder is on a bare commit: `name` is "abc1234 (detached)".
pub fn detached(name: &str) -> String {
    format!("HEAD is detached at {}. Make a branch to open a pull request.", name.trim_end_matches(" (detached)"))
}

/// No default branch could be found to measure against.
pub const NO_BASE: &str = "No base branch found (origin/main, main or master), so only changes not committed are shown.";

/// The same, for the rail's block.
pub const NO_BASE_SHORT: &str = "No base branch found. Showing changes not committed.";

/// The branch follows no remote branch.
pub fn no_upstream(branch: &str) -> String {
    format!("{branch} has no upstream, so every commit counts as not pushed.")
}

/// Under a file header that has no lines to show (a move with no edits, an empty file).
pub const NO_LINES: &str = "No lines changed.";

/// A diff over [`super::diff::LARGE_LINES`]: the button that opens it.
pub const SHOW_DIFF: &str = "Show diff";

/// The header of the files list: "Files" and its count.
pub fn files_heading(total: usize) -> String {
    format!("Files  {total}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::diff::FileChange;

    fn file(change: FileChange, binary: Option<Option<u64>>) -> FileDiff {
        FileDiff { path: "crates/approval/src/application/perf_tests.rs".into(), change, binary, added: 85, removed: 0, hunks: Vec::new(), cut: false }
    }

    #[test]
    fn the_situation_sentences_read_well() {
        use crate::domain::branch::Operation;
        assert_eq!(operation_open(Operation::Rebase, 1), "Rebase in progress. 1 file has a conflict.");
        assert_eq!(operation_open(Operation::Merge, 0), "Merge in progress. No conflicts are left.");
        assert_eq!(detached("abc1234 (detached)"), "HEAD is detached at abc1234. Make a branch to open a pull request.");
    }

    #[test]
    fn numbers_are_grouped_with_commas_and_a_true_minus() {
        assert_eq!(grouped(3_084), "3,084");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1_000_000), "1,000,000");
        assert_eq!((plus(3_084), minus(344)), ("+3,084".to_owned(), "−344".to_owned()));
        assert_eq!(files(1), "1 file");
        assert_eq!(files(38), "38 files");
        assert_eq!(unchanged(1), "1 unchanged line");
        assert_eq!(unchanged(67), "67 unchanged lines");
    }

    #[test]
    fn ages_are_short() {
        assert_eq!(ago(1000, 990), "just now");
        assert_eq!(ago(1000, 1000 - 420), "7m ago");
        assert_eq!(ago(10_000, 10_000 - 7_200), "2h ago");
        assert_eq!(ago(1_000_000, 1_000_000 - 3 * 86_400), "3d ago");
        assert_eq!(ago(100_000_000, 100_000_000 - 4 * 604_800), "4w ago");
        assert_eq!(ago(100, 200), "just now");
    }

    #[test]
    fn the_lists_sentences() {
        assert_eq!(all_changes_meta(4, 3), "4 commits and 3 files not committed");
        assert_eq!(all_changes_meta(1, 0), "1 commit");
        assert_eq!(all_changes_meta(0, 1), "1 file not committed");
        assert_eq!(all_changes_meta(0, 0), "Nothing changed yet");
        assert_eq!(uncommitted_meta(2, 1), "2 staged · 1 not staged");
        assert_eq!(uncommitted_meta(2, 0), "2 staged");
        assert_eq!(not_pushed_note(2), "2 not pushed");
        assert_eq!(not_pushed_note(0), "");
        let commit = Commit { sha: "8115fb9abcdef".into(), title: "t".into(), author: "Claude".into(), at: 1000 - 420, pushed: false };
        assert_eq!(commit_meta(&commit, 1000), "8115fb9 · Claude · 7m ago · not pushed");
        assert_eq!(commit_meta(&Commit { pushed: true, ..commit }, 1000), "8115fb9 · Claude · 7m ago");
        assert_eq!(viewed(11, 38), "11 of 38 viewed");
    }

    #[test]
    fn file_header_metas_say_what_happened() {
        assert_eq!(header_meta(&file(FileChange::Added, None), None), "crates/approval/src/application · new");
        assert_eq!(header_meta(&file(FileChange::Added, None), Some("staged")), "crates/approval/src/application · new · staged");
        assert_eq!(header_meta(&file(FileChange::Modified, None), None), "crates/approval/src/application");
        assert_eq!(header_meta(&file(FileChange::Modified, Some(Some(188_416))), None), "crates/approval/src/application · binary · 184 KB · not shown");
        assert_eq!(list_tag(&file(FileChange::Added, None)), "new");
        assert_eq!(list_tag(&file(FileChange::Modified, None)), "");
        assert_eq!(size_in_words(512), "512 B");
    }

    #[test]
    fn a_large_file_is_collapsed_in_words() {
        let mut big = file(FileChange::Modified, None);
        big.added = 1_302;
        big.removed = 1_116;
        assert_eq!(large_meta(&big), "2,418 lines changed · collapsed");
    }
}
