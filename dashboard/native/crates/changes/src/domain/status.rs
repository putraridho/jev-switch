//! `git status --porcelain=v2 --branch -z`, read into what the Branch block needs.

/// What the working folder is on.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Head {
    /// A branch, by name.
    Branch(String),
    /// A commit, not a branch (the short hash).
    Detached(String),
}

/// What happened to a path, in the index or in the working folder.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mark {
    /// New.
    Added,
    /// Changed.
    Modified,
    /// Removed.
    Deleted,
    /// Moved.
    Renamed,
    /// Copied.
    Copied,
    /// Its type changed (file to link).
    TypeChanged,
    /// Both sides changed it and the merge is open.
    Unmerged,
}

impl Mark {
    fn of(letter: char) -> Option<Self> {
        match letter {
            'A' => Some(Self::Added),
            'M' => Some(Self::Modified),
            'D' => Some(Self::Deleted),
            'R' => Some(Self::Renamed),
            'C' => Some(Self::Copied),
            'T' => Some(Self::TypeChanged),
            'U' => Some(Self::Unmerged),
            _ => None,
        }
    }
}

/// One path git reports.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Entry {
    /// Its path.
    pub path: String,
    /// Staged: what the index has changed from HEAD.
    pub staged: Option<Mark>,
    /// Not staged: what the working folder has changed from the index.
    pub unstaged: Option<Mark>,
    /// Git doesn't track it yet.
    pub untracked: bool,
}

/// A folder's git status.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Status {
    /// What it is on.
    pub head: Head,
    /// The commit is the first one still to come (no commits yet).
    pub unborn: bool,
    /// The branch it follows, as `origin/main`.
    pub upstream: Option<String>,
    /// Commits it has that the upstream hasn't.
    pub ahead: u32,
    /// Commits the upstream has that it hasn't.
    pub behind: u32,
    /// Every path that isn't clean.
    pub entries: Vec<Entry>,
}

impl Status {
    /// Reads porcelain v2 output, NUL-separated (`-z`) or one record to a line.
    pub fn parse(text: &str) -> Self {
        let mut status = Self { head: Head::Detached(String::new()), unborn: false, upstream: None, ahead: 0, behind: 0, entries: Vec::new() };
        let nul = text.contains('\0');
        let mut records = text.split(if nul { '\0' } else { '\n' });
        let mut oid = String::new();
        while let Some(record) = records.next() {
            if let Some(header) = record.strip_prefix("# ") {
                let (key, value) = header.split_once(' ').unwrap_or((header, ""));
                match key {
                    "branch.oid" => {
                        status.unborn = value == "(initial)";
                        oid = value.chars().take(7).collect();
                    }
                    "branch.head" => status.head = if value == "(detached)" { Head::Detached(String::new()) } else { Head::Branch(value.to_owned()) },
                    "branch.upstream" => status.upstream = Some(value.to_owned()),
                    "branch.ab" => {
                        for part in value.split(' ') {
                            if let Some(n) = part.strip_prefix('+') {
                                status.ahead = n.parse().unwrap_or(0);
                            } else if let Some(n) = part.strip_prefix('-') {
                                status.behind = n.parse().unwrap_or(0);
                            }
                        }
                    }
                    _ => {}
                }
                continue;
            }
            let kind = record.as_bytes().first().copied();
            match kind {
                Some(b'1') => status.entries.extend(entry(record, 9)),
                Some(b'2') => {
                    status.entries.extend(entry(record, 10));
                    if nul {
                        // The path it came from is the next record.
                        records.next();
                    }
                }
                Some(b'u') => {
                    let path = record.splitn(11, ' ').nth(10).unwrap_or_default();
                    status.entries.push(Entry { path: path.to_owned(), staged: None, unstaged: Some(Mark::Unmerged), untracked: false });
                }
                Some(b'?') => status.entries.push(Entry { path: record[2.min(record.len())..].to_owned(), staged: None, unstaged: None, untracked: true }),
                _ => {}
            }
        }
        if let Head::Detached(short) = &mut status.head {
            *short = oid;
        }
        status
    }

    /// Paths with a change in the index.
    pub fn staged(&self) -> usize {
        self.entries.iter().filter(|entry| entry.staged.is_some()).count()
    }

    /// Paths with a change only in the working folder, new files included.
    pub fn not_staged(&self) -> usize {
        self.entries.iter().filter(|entry| entry.unstaged.is_some() || entry.untracked).count()
    }

    /// Paths both sides changed that a merge has not settled.
    pub fn conflicts(&self) -> usize {
        self.entries.iter().filter(|entry| entry.unstaged == Some(Mark::Unmerged)).count()
    }

    /// The paths git doesn't track.
    pub fn untracked(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().filter(|entry| entry.untracked).map(|entry| entry.path.as_str())
    }

    /// The branch's name, if it is on one.
    pub fn branch(&self) -> Option<&str> {
        match &self.head {
            Head::Branch(name) => Some(name),
            Head::Detached(_) => None,
        }
    }
}

/// A `1` or `2` record: `<kind> XY sub mH mI mW hH hI [score] path`, `fields` in all.
fn entry(record: &str, fields: usize) -> Option<Entry> {
    let mut parts = record.splitn(fields, ' ');
    let xy = parts.nth(1)?;
    let path = parts.last()?;
    // Without -z a rename's path carries "\torigPath".
    let path = path.split('\t').next().unwrap_or(path);
    let mut letters = xy.chars();
    let (x, y) = (letters.next()?, letters.next()?);
    Some(Entry { path: path.to_owned(), staged: Mark::of(x), unstaged: Mark::of(y), untracked: false })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINES: &str = "\
# branch.oid 8115fb9aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
# branch.head claude/project-thread-xh0vka
# branch.upstream origin/claude/project-thread-xh0vka
# branch.ab +2 -1
1 M. N... 100644 100644 100644 aaaa bbbb crates/a/src/domain/permission_rule.rs
1 A. N... 000000 100644 100644 0000 cccc crates/a/src/application/perf_tests.rs
1 .M N... 100644 100644 100644 dddd dddd src/lib.rs
2 R. N... 100644 100644 100644 eeee ffff R100 new name.rs\told name.rs
u UU N... 100644 100644 100644 100644 1 2 3 conflict.rs
? shared/json_object.rs
! target/
";

    #[test]
    fn the_branch_header_is_read() {
        let status = Status::parse(LINES);
        assert_eq!(status.head, Head::Branch("claude/project-thread-xh0vka".into()));
        assert_eq!(status.upstream.as_deref(), Some("origin/claude/project-thread-xh0vka"));
        assert_eq!((status.ahead, status.behind), (2, 1));
        assert_eq!(status.branch(), Some("claude/project-thread-xh0vka"));
    }

    #[test]
    fn staged_and_not_staged_are_counted_apart() {
        let status = Status::parse(LINES);
        assert_eq!(status.staged(), 3, "two modified/added and a rename");
        // The .M file, the conflict and the untracked one.
        assert_eq!(status.not_staged(), 3);
        assert_eq!(status.untracked().collect::<Vec<_>>(), vec!["shared/json_object.rs"]);
        assert_eq!(status.entries[0].staged, Some(Mark::Modified));
        assert_eq!(status.entries[1].staged, Some(Mark::Added));
        assert_eq!(status.entries[3].path, "new name.rs");
    }

    #[test]
    fn nul_separated_output_reads_the_same_and_skips_the_rename_origin() {
        let nul = "# branch.oid abc1234def\0# branch.head main\0# branch.ab +0 -0\x002 R. N... 100644 100644 100644 e f R100 new.rs\0old.rs\x001 .M N... 100644 100644 100644 d d dir/with space.rs\0? new thing.rs\0";
        let status = Status::parse(nul);
        assert_eq!(status.entries.len(), 3);
        assert_eq!(status.entries[0].path, "new.rs");
        assert_eq!(status.entries[1].path, "dir/with space.rs");
        assert_eq!(status.entries[2].path, "new thing.rs");
        assert_eq!((status.staged(), status.not_staged()), (1, 2));
    }

    #[test]
    fn a_detached_head_and_a_branch_with_no_commits_are_told_apart() {
        let status = Status::parse("# branch.oid 1234567890abcdef\n# branch.head (detached)\n");
        assert_eq!(status.head, Head::Detached("1234567".into()));
        let fresh = Status::parse("# branch.oid (initial)\n# branch.head main\n");
        assert!(fresh.unborn);
        assert_eq!(fresh.upstream, None);
    }

    #[test]
    fn a_clean_folder_has_nothing_to_count() {
        let status = Status::parse("# branch.oid abc\n# branch.head main\n");
        assert_eq!((status.staged(), status.not_staged()), (0, 0));
    }
}
