//! A file open in the editor. The root of its edits: it refuses typing while a turn writes the
//! file or when the file is too big, marks the lines Claude changed this session and the lines
//! you haven't saved, and when Claude writes a file you had unsaved edits in, holds the merge
//! until you choose.

use std::collections::BTreeSet;

use super::merge::{changed_lines, keep_both, stretch, Merged};

/// Whether the buffer takes typing.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Lock {
    /// It does.
    #[default]
    Free,
    /// A turn is writing this file: read-only until the turn ends.
    ClaudeWriting,
    /// Over 2 MB or 20,000 lines: read-only.
    TooBig,
}

/// A line's mark in the gutter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mark {
    /// Claude changed it in this session (an added bar).
    Claude,
    /// You changed it and haven't saved (an ink bar).
    Unsaved,
}

/// Why typing was refused.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refused {
    /// The buffer is locked.
    Locked(Lock),
    /// Claude wrote the file while you had edits: choose how to merge first.
    Conflict,
}

/// How to settle Claude's write over your unsaved edits.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Resolve {
    /// Your lines and Claude's, merged by line (the default).
    KeepBoth,
    /// Claude's file; your unsaved lines are dropped.
    TakeClaudes,
}

/// What Claude's write did to the buffer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Wrote {
    /// Nothing was unsaved: the buffer shows Claude's file.
    Reloaded,
    /// You had unsaved lines: the merge waits for [`Buffer::resolve`].
    Conflict,
    /// Claude wrote what the buffer already holds.
    Same,
}

/// A file in the editor.
#[derive(Clone, Debug, Default)]
pub struct Buffer {
    path: String,
    /// The file as last read or written.
    saved: Vec<String>,
    /// What the editor shows.
    lines: Vec<String>,
    /// Whether the file ends with a line break.
    trailing_break: bool,
    /// Whether its line breaks are Windows' (`\r\n`), kept when it is written.
    crlf: bool,
    /// Lines of `saved` (from 0) Claude changed this session.
    claude: BTreeSet<usize>,
    lock: Lock,
    /// Claude's file and the merge, while you choose.
    conflict: Option<(Vec<String>, Merged)>,
}

fn split(text: &str) -> (Vec<String>, bool) {
    let trailing = text.ends_with('\n');
    let body = text.strip_suffix('\n').unwrap_or(text);
    let lines = if text.is_empty() { Vec::new() } else { body.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l).to_owned()).collect() };
    (lines, trailing)
}

impl Buffer {
    /// `path` as read, `text` its contents, `claude` the lines (from 0) Claude changed in it
    /// this session; `too_big` opens it read-only.
    pub fn open(path: &str, text: &str, claude: BTreeSet<usize>, too_big: bool) -> Self {
        let (lines, trailing_break) = split(text);
        let crlf = text.contains("\r\n");
        Self { path: path.to_owned(), saved: lines.clone(), lines, trailing_break, crlf, claude, lock: if too_big { Lock::TooBig } else { Lock::Free }, conflict: None }
    }

    /// The file's path from the session's root.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The lines the editor shows.
    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    /// The text the editor shows, as it would be written.
    pub fn text(&self) -> String {
        let text = join(&self.lines, self.trailing_break);
        if self.crlf {
            text.replace('\n', "\r\n")
        } else {
            text
        }
    }

    /// Whether the buffer takes typing.
    pub fn lock(&self) -> Lock {
        self.lock
    }

    /// Whether you have lines not written yet.
    pub fn is_dirty(&self) -> bool {
        self.lines != self.saved
    }

    /// Claude's file, while a merge waits for you.
    pub fn claudes_version(&self) -> Option<&[String]> {
        self.conflict.as_ref().map(|(theirs, _)| theirs.as_slice())
    }

    /// Whether a merge waits for you.
    pub fn in_conflict(&self) -> bool {
        self.conflict.is_some()
    }

    /// The editor's text changed to `text`.
    pub fn edit(&mut self, text: &str) -> Result<(), Refused> {
        if self.lock != Lock::Free {
            return Err(Refused::Locked(self.lock));
        }
        if self.conflict.is_some() {
            return Err(Refused::Conflict);
        }
        let (lines, trailing) = split(text);
        self.lines = lines;
        self.trailing_break = trailing;
        Ok(())
    }

    /// The text was written to disk.
    pub fn saved(&mut self) {
        self.claude = self.claude_in_view();
        self.saved = self.lines.clone();
    }

    /// A turn started (`true`) or stopped (`false`) writing this file.
    pub fn claude_writing(&mut self, writing: bool) {
        if self.lock != Lock::TooBig {
            self.lock = if writing { Lock::ClaudeWriting } else { Lock::Free };
        }
    }

    /// Claude wrote `text` to the file.
    pub fn claude_wrote(&mut self, text: &str) -> Wrote {
        let (theirs, trailing) = split(text);
        if theirs == self.saved {
            return Wrote::Same;
        }
        if !self.is_dirty() {
            self.claude = carry(&self.claude, &self.saved, &theirs, true);
            self.saved = theirs.clone();
            self.lines = theirs;
            self.trailing_break = trailing;
            return Wrote::Reloaded;
        }
        let merged = keep_both(&self.saved, &self.lines, &theirs);
        self.conflict = Some((theirs, merged));
        self.trailing_break = trailing;
        Wrote::Conflict
    }

    /// Settles a waiting merge. Keep both leaves your lines unsaved over Claude's file.
    pub fn resolve(&mut self, how: Resolve) {
        let Some((theirs, merged)) = self.conflict.take() else { return };
        self.claude = carry(&self.claude, &self.saved, &theirs, true);
        self.saved = theirs.clone();
        self.lines = match how {
            Resolve::KeepBoth => merged.lines,
            Resolve::TakeClaudes => theirs,
        };
    }

    /// Claude's marks moved onto the lines on screen: lines before your edit keep their place,
    /// lines after it move with it, lines inside it are yours.
    fn claude_in_view(&self) -> BTreeSet<usize> {
        carry(&self.claude, &self.saved, &self.lines, false)
    }

    /// Each line's mark, for the lines on screen.
    pub fn marks(&self) -> Vec<Option<Mark>> {
        let unsaved = changed_lines(&self.saved, &self.lines);
        let claude = self.claude_in_view();
        (0..self.lines.len())
            .map(|i| {
                if unsaved.contains(&i) {
                    Some(Mark::Unsaved)
                } else if claude.contains(&i) {
                    Some(Mark::Claude)
                } else {
                    None
                }
            })
            .collect()
    }

    /// How many lines you haven't saved, and how many Claude changed this session.
    pub fn counts(&self) -> (usize, usize) {
        let marks = self.marks();
        (marks.iter().filter(|m| **m == Some(Mark::Unsaved)).count(), marks.iter().filter(|m| **m == Some(Mark::Claude)).count())
    }
}

/// Line marks of `old` carried onto `new`; with `claudes`, the lines that changed between them
/// are Claude's and marked too.
fn carry(marks: &BTreeSet<usize>, old: &[String], new: &[String], claudes: bool) -> BTreeSet<usize> {
    let Some(s) = stretch(old, new) else { return marks.clone() };
    let grown = s.new_lines.len() as isize - s.old_lines.len() as isize;
    let mut out: BTreeSet<usize> = marks
        .iter()
        .filter_map(|&i| {
            if i < s.old_lines.start {
                Some(i)
            } else if i >= s.old_lines.end {
                Some((i as isize + grown) as usize)
            } else {
                None
            }
        })
        .collect();
    if claudes {
        out.extend(s.new_lines.clone());
    }
    out
}

fn join(lines: &[String], trailing: bool) -> String {
    let mut text = lines.join("\n");
    if trailing && !lines.is_empty() {
        text.push('\n');
    }
    text
}

/// A mention of lines of a file, as added to the message: `src/a.svelte:14-15` (from 1).
pub fn lines_ref(path: &str, first: usize, last: usize) -> String {
    if first == last {
        format!("{path}:{first}")
    } else {
        format!("{path}:{first}-{last}")
    }
}

/// The line and column (from 1) of a byte offset in `text`, counting characters.
pub fn line_col(text: &str, offset: usize) -> (usize, usize) {
    let offset = offset.min(text.len());
    let before = &text[..text.floor_char_boundary_compat(offset)];
    let line = before.matches('\n').count() + 1;
    let col = before.rsplit_once('\n').map_or(before, |(_, last)| last).chars().count() + 1;
    (line, col)
}

/// The lines (from 0) a byte range of `text` touches.
pub fn lines_of(text: &str, range: std::ops::Range<usize>) -> (usize, usize) {
    let start = range.start.min(text.len());
    let end = range.end.min(text.len()).max(start);
    let first = text[..text.floor_char_boundary_compat(start)].matches('\n').count();
    // A selection that ends right after a line break ends on the line before it.
    let end_at = if end > start && text[..end].ends_with('\n') { end - 1 } else { end };
    let last = text[..text.floor_char_boundary_compat(end_at)].matches('\n').count();
    (first, last.max(first))
}

/// `str::floor_char_boundary` for the toolchain this builds on.
trait FloorBoundary {
    fn floor_char_boundary_compat(&self, at: usize) -> usize;
}

impl FloorBoundary for str {
    fn floor_char_boundary_compat(&self, at: usize) -> usize {
        (0..=at.min(self.len())).rev().find(|i| self.is_char_boundary(*i)).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "a\nb\nc\nd\n";

    #[test]
    fn your_lines_are_marked_until_saved_and_claudes_move_with_them() {
        let mut buffer = Buffer::open("x.svelte", FILE, BTreeSet::from([3]), false);
        assert_eq!(buffer.marks(), [None, None, None, Some(Mark::Claude)]);
        buffer.edit("a\nb\nnew\nc\nd\n").unwrap();
        assert!(buffer.is_dirty());
        assert_eq!(buffer.marks(), [None, None, Some(Mark::Unsaved), None, Some(Mark::Claude)]);
        assert_eq!(buffer.counts(), (1, 1));
        buffer.saved();
        assert!(!buffer.is_dirty());
        assert_eq!(buffer.marks(), [None, None, None, None, Some(Mark::Claude)]);
        assert_eq!(buffer.text(), "a\nb\nnew\nc\nd\n");
    }

    #[test]
    fn typing_is_refused_while_claude_writes_and_when_too_big() {
        let mut buffer = Buffer::open("x", FILE, BTreeSet::new(), false);
        buffer.claude_writing(true);
        assert_eq!(buffer.edit("z"), Err(Refused::Locked(Lock::ClaudeWriting)));
        buffer.claude_writing(false);
        assert_eq!(buffer.edit("z"), Ok(()));
        let mut big = Buffer::open("x", FILE, BTreeSet::new(), true);
        big.claude_writing(false);
        assert_eq!(big.edit("z"), Err(Refused::Locked(Lock::TooBig)));
    }

    #[test]
    fn claudes_write_reloads_a_clean_buffer_and_waits_on_a_dirty_one() {
        let mut clean = Buffer::open("x", FILE, BTreeSet::new(), false);
        assert_eq!(clean.claude_wrote(FILE), Wrote::Same);
        assert_eq!(clean.claude_wrote("A\nb\nc\nd\n"), Wrote::Reloaded);
        assert_eq!(clean.lines()[0], "A");

        let mut dirty = Buffer::open("x", FILE, BTreeSet::new(), false);
        dirty.edit("a\nb\nc\nmine\n").unwrap();
        assert_eq!(dirty.claude_wrote("theirs\nb\nc\nd\n"), Wrote::Conflict);
        assert_eq!(dirty.edit("typing"), Err(Refused::Conflict));
        assert_eq!(dirty.claudes_version().map(|l| l[0].as_str()), Some("theirs"));
        dirty.resolve(Resolve::KeepBoth);
        assert_eq!(dirty.text(), "theirs\nb\nc\nmine\n");
        assert_eq!(dirty.marks()[3], Some(Mark::Unsaved));

        let mut taken = Buffer::open("x", FILE, BTreeSet::new(), false);
        taken.edit("a\nb\nc\nmine\n").unwrap();
        taken.claude_wrote("theirs\nb\nc\nd\n");
        taken.resolve(Resolve::TakeClaudes);
        assert!(!taken.is_dirty());
        assert_eq!(taken.lines()[3], "d");
    }

    #[test]
    fn mentions_and_positions_count_from_one() {
        assert_eq!(lines_ref("src/a.svelte", 14, 15), "src/a.svelte:14-15");
        assert_eq!(lines_ref("a", 3, 3), "a:3");
        assert_eq!(line_col("ab\ncdé\nx", 7), (2, 4));
        assert_eq!(line_col("ab", 0), (1, 1));
        assert_eq!(lines_of("a\nb\nc\n", 2..6), (1, 2));
        assert_eq!(lines_of("a\nb\nc\n", 2..4), (1, 1));
        assert_eq!(lines_of("a\nb", 3..3), (1, 1));
    }

    #[test]
    fn windows_line_breaks_read_as_lines() {
        let buffer = Buffer::open("x", "a\r\nb\r\n", BTreeSet::new(), false);
        assert_eq!(buffer.lines(), ["a", "b"]);
        assert_eq!(buffer.text(), "a\r\nb\r\n");
    }
}
