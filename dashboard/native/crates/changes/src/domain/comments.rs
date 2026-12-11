//! Review comments on diff lines: drafts until they are sent, then one message to the session's
//! agent. A comment is anchored to line numbers and the lines' text, so a line that changes
//! later leaves it where it was, marked outdated. Pure: times arrive as words.

use std::collections::BTreeSet;

use super::diff::{DiffLine, FileDiff, Hunk};
use super::pull::tokens;

/// Which numbering an anchor counts in.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Side {
    /// Line numbers after the change (added and unchanged lines).
    New,
    /// Line numbers before the change (a removed line).
    Old,
}

impl Side {
    fn number(self, line: &DiffLine) -> Option<u32> {
        match self {
            Side::New => line.new,
            Side::Old => line.old,
        }
    }
}

/// Where a comment stands: a file, a run of lines and what they said when it was written.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Anchor {
    /// The file's path.
    pub path: String,
    /// The numbering of `first` and `last`.
    pub side: Side,
    /// The first line of the run.
    pub first: u32,
    /// The last line of the run (the comment sits under it).
    pub last: u32,
    /// The lines' text when the comment was written.
    pub quoted: Vec<String>,
}

impl Anchor {
    /// The run of `lines` of one hunk, `from..=to` (positions in the hunk), of the file at `path`.
    pub fn of(path: &str, hunk: &Hunk, from: usize, to: usize) -> Option<Self> {
        let picked = hunk.lines.get(from..=to)?;
        let side = if picked.iter().any(|line| line.new.is_some()) { Side::New } else { Side::Old };
        let numbers: Vec<u32> = picked.iter().filter_map(|line| side.number(line)).collect();
        let (first, last) = (*numbers.first()?, *numbers.last()?);
        let quoted = picked.iter().filter(|line| side.number(line).is_some()).map(|line| line.text.to_string()).collect();
        Some(Self { path: path.to_owned(), side, first, last, quoted })
    }

    /// "line 71" or "lines 73–75".
    pub fn label(&self) -> String {
        if self.first == self.last {
            format!("line {}", self.first)
        } else {
            format!("lines {}–{}", self.first, self.last)
        }
    }

    /// "permission_rule.rs:73–75", as the chat message links it.
    pub fn link(&self) -> String {
        let name = self.path.rsplit('/').next().unwrap_or(&self.path);
        if self.first == self.last {
            format!("{name}:{}", self.first)
        } else {
            format!("{name}:{}–{}", self.first, self.last)
        }
    }

    /// Where the run ends in `file`: the hunk and the line position, `None` when no hunk holds
    /// that line any more.
    pub fn locate(&self, file: &FileDiff) -> Option<(usize, usize)> {
        file.hunks.iter().enumerate().find_map(|(h, hunk)| hunk.lines.iter().position(|line| self.side.number(line) == Some(self.last)).map(|l| (h, l)))
    }

    /// The lines are no longer what they were: gone from the diff, or their text changed.
    pub fn is_outdated(&self, file: &FileDiff) -> bool {
        let Some((h, end)) = self.locate(file) else { return true };
        let lines = &file.hunks[h].lines;
        let found: Vec<&DiffLine> = lines[..=end].iter().rev().filter(|line| self.side.number(line).is_some()).take(self.quoted.len()).collect();
        found.len() != self.quoted.len() || found.iter().rev().zip(&self.quoted).any(|(line, old)| *line.text != **old)
    }
}

/// Where a comment is in its life.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Status {
    /// Written, not sent.
    Draft,
    /// Sent to the agent at `at`; `print` is the file's fingerprint then.
    Sent {
        /// The time, as words.
        at: String,
        /// The file's fingerprint when it was sent.
        print: u64,
    },
    /// The file changed after it was sent: the agent's turn touched it.
    Addressed {
        /// When it was sent.
        at: String,
    },
}

/// One comment.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Comment {
    /// Its identity for the session.
    pub id: u64,
    /// Where it stands.
    pub anchor: Anchor,
    /// What it says.
    pub body: String,
    /// When it was written, as words.
    pub at: String,
    /// Where it is in its life.
    pub status: Status,
}

impl Comment {
    /// It has not been sent.
    pub fn is_draft(&self) -> bool {
        self.status == Status::Draft
    }
}

/// The session's comments: the aggregate that numbers them and says what may be sent.
#[derive(Clone, Debug, Default)]
pub struct Comments {
    items: Vec<Comment>,
    next: u64,
}

impl Comments {
    /// Every comment, oldest first.
    pub fn all(&self) -> &[Comment] {
        &self.items
    }

    /// Adds a draft and returns its id.
    pub fn add(&mut self, anchor: Anchor, body: &str, at: &str) -> u64 {
        self.next += 1;
        self.items.push(Comment { id: self.next, anchor, body: body.trim().to_owned(), at: at.to_owned(), status: Status::Draft });
        self.next
    }

    /// Changes what comment `id` says.
    pub fn edit(&mut self, id: u64, body: &str) {
        if let Some(comment) = self.items.iter_mut().find(|c| c.id == id) {
            comment.body = body.trim().to_owned();
        }
    }

    /// Removes comment `id`.
    pub fn delete(&mut self, id: u64) {
        self.items.retain(|c| c.id != id);
    }

    /// Removes every draft.
    pub fn discard_drafts(&mut self) {
        self.items.retain(|c| !c.is_draft());
    }

    /// The comment `id`.
    pub fn get(&self, id: u64) -> Option<&Comment> {
        self.items.iter().find(|c| c.id == id)
    }

    /// The drafts.
    pub fn drafts(&self) -> impl Iterator<Item = &Comment> {
        self.items.iter().filter(|c| c.is_draft())
    }

    /// How many drafts.
    pub fn draft_count(&self) -> usize {
        self.drafts().count()
    }

    /// How many files the drafts are on.
    pub fn draft_files(&self) -> usize {
        self.drafts().map(|c| c.anchor.path.as_str()).collect::<BTreeSet<_>>().len()
    }

    /// The comments on `path` that still count for its bubble: drafts and sent ones not yet
    /// addressed.
    pub fn open_on(&self, path: &str) -> usize {
        self.items.iter().filter(|c| c.anchor.path == path && !matches!(c.status, Status::Addressed { .. })).count()
    }

    /// Every comment that is not addressed.
    pub fn open_count(&self) -> usize {
        self.items.iter().filter(|c| !matches!(c.status, Status::Addressed { .. })).count()
    }

    /// The message the drafts make: a title and, for each, its link, its lines and its words.
    pub fn message(&self) -> String {
        let drafts: Vec<&Comment> = self.drafts().collect();
        let mut text = format!("{} review comment{}\n", drafts.len(), if drafts.len() == 1 { "" } else { "s" });
        for comment in drafts {
            text.push_str(&format!("\n{}\n", comment.anchor.link()));
            for line in &comment.anchor.quoted {
                text.push_str(&format!("> {line}\n"));
            }
            text.push_str(&format!("{}\n", comment.body));
        }
        text
    }

    /// What sending costs, as the bar says it: "about 0.9k tokens".
    pub fn cost(&self) -> String {
        format!("about {} tokens", tokens(self.message().chars().count().div_ceil(4)))
    }

    /// The drafts become sent; `print` gives each file's fingerprint now.
    pub fn mark_sent(&mut self, at: &str, print: impl Fn(&str) -> u64) {
        for comment in self.items.iter_mut().filter(|c| c.is_draft()) {
            comment.status = Status::Sent { at: at.to_owned(), print: print(&comment.anchor.path) };
        }
    }

    /// A sent comment whose file now reads differently was addressed. `print` gives a file's
    /// fingerprint now, `None` when it is no longer changed (the work landed).
    pub fn settle(&mut self, print: impl Fn(&str) -> Option<u64>) {
        for comment in &mut self.items {
            if let Status::Sent { at, print: then } = &comment.status {
                if print(&comment.anchor.path) != Some(*then) {
                    comment.status = Status::Addressed { at: at.clone() };
                }
            }
        }
    }

    /// Removes the comment's resolved state: addressed comments leave when the person resolves.
    pub fn resolve(&mut self, id: u64) {
        self.items.retain(|c| !(c.id == id && matches!(c.status, Status::Addressed { .. })));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::super::diff::LineKind;
    use super::*;

    fn line(kind: LineKind, old: Option<u32>, new: Option<u32>, text: &str) -> DiffLine {
        DiffLine { kind, old, new, text: Arc::from(text), no_newline: false }
    }

    fn file() -> FileDiff {
        FileDiff {
            path: "crates/approval/src/domain/permission_rule.rs".into(),
            change: super::super::diff::FileChange::Modified,
            binary: None,
            added: 2,
            removed: 1,
            hunks: vec![Hunk {
                old_start: 70,
                new_start: 70,
                signature: Arc::from(""),
                lines: vec![
                    line(LineKind::Context, Some(70), Some(70), "}"),
                    line(LineKind::Removed, Some(71), None, "let a = 1;"),
                    line(LineKind::Added, None, Some(71), "let a = || 1;"),
                    line(LineKind::Added, None, Some(72), "let b = 2;"),
                ],
            }],
            cut: false,
        }
    }

    #[test]
    fn a_run_is_named_by_its_lines() {
        let file = file();
        let one = Anchor::of(&file.path, &file.hunks[0], 2, 2).expect("anchor");
        assert_eq!(one.label(), "line 71");
        assert_eq!(one.link(), "permission_rule.rs:71");
        let two = Anchor::of(&file.path, &file.hunks[0], 2, 3).expect("anchor");
        assert_eq!(two.label(), "lines 71–72");
        assert_eq!(two.quoted, ["let a = || 1;", "let b = 2;"]);
        let removed = Anchor::of(&file.path, &file.hunks[0], 1, 1).expect("anchor");
        assert_eq!((removed.side, removed.first), (Side::Old, 71));
    }

    #[test]
    fn an_anchor_finds_its_line_and_notices_when_it_changed() {
        let mut file = file();
        let anchor = Anchor::of(&file.path, &file.hunks[0], 2, 3).expect("anchor");
        assert_eq!(anchor.locate(&file), Some((0, 3)));
        assert!(!anchor.is_outdated(&file));
        file.hunks[0].lines[3].text = Arc::from("let b = 3;");
        assert!(anchor.is_outdated(&file));
        file.hunks[0].lines.truncate(2);
        assert_eq!(anchor.locate(&file), None);
        assert!(anchor.is_outdated(&file));
    }

    #[test]
    fn drafts_count_by_file_and_send_as_one_message() {
        let file = file();
        let mut comments = Comments::default();
        let a = Anchor::of(&file.path, &file.hunks[0], 2, 2).expect("anchor");
        let b = Anchor::of("src/prompt.rs", &file.hunks[0], 3, 3).expect("anchor");
        let first = comments.add(a, "  Walks twice.  ", "2:41 PM");
        comments.add(b, "Keep the wording.", "2:42 PM");
        assert_eq!((comments.draft_count(), comments.draft_files()), (2, 2));
        assert_eq!(comments.get(first).map(|c| c.body.as_str()), Some("Walks twice."));
        let message = comments.message();
        assert!(message.starts_with("2 review comments\n"));
        assert!(message.contains("permission_rule.rs:71\n> let a = || 1;\nWalks twice."));
        assert!(comments.cost().starts_with("about "));
    }

    #[test]
    fn sent_comments_settle_when_the_file_moves_and_resolve_by_hand() {
        let file = file();
        let mut comments = Comments::default();
        let id = comments.add(Anchor::of(&file.path, &file.hunks[0], 2, 2).expect("anchor"), "x", "2:41 PM");
        comments.mark_sent("2:44 PM", |_| 7);
        assert_eq!(comments.draft_count(), 0);
        comments.settle(|_| Some(7));
        assert!(matches!(comments.get(id).map(|c| &c.status), Some(Status::Sent { .. })));
        comments.settle(|_| Some(8));
        assert!(matches!(comments.get(id).map(|c| &c.status), Some(Status::Addressed { .. })));
        assert_eq!(comments.open_count(), 0);
        comments.resolve(id);
        assert!(comments.all().is_empty());
    }

    #[test]
    fn discarding_keeps_what_was_sent() {
        let file = file();
        let mut comments = Comments::default();
        let anchor = Anchor::of(&file.path, &file.hunks[0], 2, 2).expect("anchor");
        comments.add(anchor.clone(), "one", "t");
        comments.mark_sent("t", |_| 1);
        comments.add(anchor, "two", "t");
        comments.discard_drafts();
        assert_eq!(comments.all().len(), 1);
    }
}
