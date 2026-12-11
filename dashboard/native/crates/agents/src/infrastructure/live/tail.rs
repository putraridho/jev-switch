//! Following an append-only log by its size: each poll reads only the bytes added since the
//! last one, so a long log is read once in all. A file that shrank or was replaced is read
//! again from its start. Smaller than `jev_usage_io::tail::TailReader` on purpose: a poll
//! that finds nothing new costs one `stat`, with no buffer allocated.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;

/// The longest line kept; a longer one is dropped whole.
const MAX_LINE: usize = 64 * 1024;

/// One followed file.
#[derive(Debug)]
pub struct LineTail {
    path: PathBuf,
    offset: u64,
    carry: Vec<u8>,
    skipping: bool,
}

impl LineTail {
    /// Follows `path` from its start; nothing is read yet.
    pub fn new(path: PathBuf) -> Self {
        Self { path, offset: 0, carry: Vec::new(), skipping: false }
    }

    /// Calls `on_line` with every complete line added since the last poll (without its
    /// newline) and returns how many there were. A missing file is no lines.
    pub fn poll(&mut self, on_line: &mut dyn FnMut(&[u8])) -> usize {
        let Ok(len) = std::fs::metadata(&self.path).map(|m| m.len()) else {
            return 0;
        };
        if len < self.offset {
            self.offset = 0;
            self.carry.clear();
            self.skipping = false;
        }
        if len == self.offset {
            return 0;
        }
        let Ok(mut file) = File::open(&self.path) else {
            return 0;
        };
        if file.seek(SeekFrom::Start(self.offset)).is_err() {
            return 0;
        }
        let mut added = Vec::new();
        let Ok(read) = file.take(len.saturating_sub(self.offset)).read_to_end(&mut added) else {
            return 0;
        };
        self.offset = self.offset.saturating_add(u64::try_from(read).unwrap_or(u64::MAX));
        self.feed(&added, on_line)
    }

    fn feed(&mut self, bytes: &[u8], on_line: &mut dyn FnMut(&[u8])) -> usize {
        let mut lines = 0;
        let mut rest = bytes;
        while let Some(end) = rest.iter().position(|b| *b == b'\n') {
            let (piece, after) = rest.split_at(end);
            if !self.skipping && self.carry.len().saturating_add(piece.len()) <= MAX_LINE {
                if self.carry.is_empty() {
                    on_line(piece);
                } else {
                    self.carry.extend_from_slice(piece);
                    on_line(&self.carry);
                }
                lines += 1;
            }
            self.carry.clear();
            self.skipping = false;
            rest = after.get(1..).unwrap_or_default();
        }
        if !self.skipping {
            if self.carry.len().saturating_add(rest.len()) > MAX_LINE {
                self.carry.clear();
                self.skipping = true;
            } else {
                self.carry.extend_from_slice(rest);
            }
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("flashboard-agents-tail-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("log.jsonl")
    }

    fn collect(tail: &mut LineTail) -> Vec<String> {
        let mut out = Vec::new();
        tail.poll(&mut |line| out.push(String::from_utf8_lossy(line).into_owned()));
        out
    }

    #[test]
    fn only_new_complete_lines_are_read_and_a_partial_one_waits() {
        let path = scratch("partial");
        let mut tail = LineTail::new(path.clone());
        assert!(collect(&mut tail).is_empty(), "a missing file is no lines");
        std::fs::write(&path, "one\ntw").unwrap();
        assert_eq!(collect(&mut tail), ["one"]);
        let mut f = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
        write!(f, "o\nthree\n").unwrap();
        assert_eq!(collect(&mut tail), ["two", "three"]);
        assert!(collect(&mut tail).is_empty(), "nothing new");
    }

    #[test]
    fn a_replaced_shorter_file_is_read_from_its_start() {
        let path = scratch("replaced");
        let mut tail = LineTail::new(path.clone());
        std::fs::write(&path, "a long first line\n").unwrap();
        assert_eq!(collect(&mut tail), ["a long first line"]);
        std::fs::write(&path, "new\n").unwrap();
        assert_eq!(collect(&mut tail), ["new"]);
    }

    #[test]
    fn an_overlong_line_is_dropped_whole() {
        let path = scratch("long");
        let mut tail = LineTail::new(path.clone());
        let long = "x".repeat(MAX_LINE + 10);
        std::fs::write(&path, format!("{long}\nshort\n")).unwrap();
        assert_eq!(collect(&mut tail), ["short"]);
    }
}
