//! A long `!command` output kept whole on disk, with a digest for the next message: the
//! message carries what it always did (the end of the output) plus the lines that look like
//! errors or warnings from anywhere in it, its first lines, and the file with all of it, which
//! the model can read for anything else. Nothing is lost: the file is the whole output.

use std::io::Write;
use std::path::{Path, PathBuf};

use super::{SHELL_KEEP_BYTES, SHELL_KEEP_LINES};

/// Lines that look like trouble, kept from anywhere in the output.
const NOTABLE_MAX: usize = 40;
/// The first lines of the output, kept for the digest.
const HEAD_LINES: usize = 10;
/// Characters of one digest line.
const LINE_CHARS: usize = 300;
/// The file stops growing here; the note says so.
const FILE_MAX_BYTES: u64 = 50 * 1024 * 1024;
/// Output files older than this are removed when a new one is written.
const KEEP_FOR: std::time::Duration = std::time::Duration::from_secs(7 * 24 * 3600);

/// What a long output left behind: the file and the digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FullOutput {
    /// The file with the whole output, as the model should name it (relative to the project).
    pub path: String,
    pub lines: usize,
    pub bytes: u64,
    /// The file stopped growing at [`FILE_MAX_BYTES`].
    pub capped: bool,
    /// Lines that look like errors, warnings or failures, oldest first, and how many there were.
    pub notable: Vec<String>,
    pub notable_total: usize,
    /// The first lines.
    pub head: Vec<String>,
}

/// Collects a running output; writes it to a file once it is longer than the tail kept in the
/// message (a short output stays as it is, with no file).
pub struct Keeper {
    /// `<project>/.jev/outputs`.
    dir: PathBuf,
    project: PathBuf,
    /// Everything so far, while it is short enough to need no file.
    early: Vec<String>,
    early_bytes: usize,
    file: Option<(std::io::BufWriter<std::fs::File>, PathBuf)>,
    /// Bytes written to the file so far.
    written: u64,
    failed: bool,
    lines: usize,
    bytes: u64,
    capped: bool,
    notable: Vec<String>,
    notable_total: usize,
    head: Vec<String>,
    /// The last piece ended mid-line.
    unfinished: bool,
}

impl Keeper {
    pub fn new(project: &Path) -> Self {
        Self {
            dir: project.join(".jev").join("outputs"),
            project: project.to_path_buf(),
            early: Vec::new(),
            early_bytes: 0,
            file: None,
            written: 0,
            failed: false,
            lines: 0,
            bytes: 0,
            capped: false,
            notable: Vec::new(),
            notable_total: 0,
            head: Vec::new(),
            unfinished: false,
        }
    }

    /// One piece as read (a line with its `\n`, or part of a very long line).
    pub fn push(&mut self, piece: &str, command: &str) {
        let starts_line = !self.unfinished;
        self.unfinished = !piece.ends_with('\n');
        self.bytes += piece.len() as u64;
        if starts_line {
            self.lines += 1;
            let line = piece.trim_end_matches(['\n', '\r']);
            if self.head.len() < HEAD_LINES {
                self.head.push(clip(line));
            }
            if notable(line) {
                self.notable_total += 1;
                if self.notable.len() < NOTABLE_MAX {
                    self.notable.push(clip(line));
                }
            }
        }
        if self.failed {
            return;
        }
        if self.file.is_none() {
            self.early_bytes += piece.len();
            self.early.push(piece.to_string());
            if self.early.len() <= SHELL_KEEP_LINES && self.early_bytes <= SHELL_KEEP_BYTES {
                return;
            }
            match self.open(command) {
                Some(f) => self.file = Some(f),
                None => {
                    self.failed = true;
                    self.early.clear();
                    return;
                }
            }
            let early = std::mem::take(&mut self.early);
            for p in early {
                self.write(&p);
            }
            return;
        }
        self.write(piece);
    }

    fn write(&mut self, piece: &str) {
        let Some((f, _)) = self.file.as_mut() else { return };
        if self.written >= FILE_MAX_BYTES {
            self.capped = true;
            return;
        }
        if f.write_all(piece.as_bytes()).is_err() {
            self.failed = true;
        }
        self.written += piece.len() as u64;
    }

    /// Make `<project>/.jev/outputs/<time>-<command>.log`, with a `.gitignore` that keeps the
    /// folder out of git, and remove week-old outputs.
    fn open(&self, command: &str) -> Option<(std::io::BufWriter<std::fs::File>, PathBuf)> {
        std::fs::create_dir_all(&self.dir).ok()?;
        let ignore = self.dir.join(".gitignore");
        if !ignore.exists() {
            let _ = std::fs::write(&ignore, "*\n");
        }
        prune(&self.dir);
        let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        let path = self.dir.join(format!("{ms}-{}.log", slug(command)));
        let f = std::fs::OpenOptions::new().create_new(true).write(true).open(&path).ok()?;
        Some((std::io::BufWriter::new(f), path))
    }

    /// The file and digest, or `None` when the output was short (or no file could be written).
    pub fn finish(self) -> Option<FullOutput> {
        let (mut f, path) = self.file?;
        if f.flush().is_err() || self.failed {
            return None;
        }
        let shown = path.strip_prefix(&self.project).map_or_else(|_| path.display().to_string(), |p| p.display().to_string());
        Some(FullOutput { path: shown, lines: self.lines, bytes: self.bytes, capped: self.capped, notable: self.notable, notable_total: self.notable_total, head: self.head })
    }
}

/// Looks like an error, a warning or a failure.
fn notable(line: &str) -> bool {
    let l = line.to_ascii_lowercase();
    ["error", "warning", "warn:", "fail", "panic", "exception", "traceback", "fatal", "assert", "denied", "not found", "undefined"].iter().any(|w| l.contains(w))
}

fn clip(line: &str) -> String {
    if line.chars().count() > LINE_CHARS {
        format!("{}…", line.chars().take(LINE_CHARS).collect::<String>())
    } else {
        line.to_string()
    }
}

/// A file-name piece from the command: `cargo-test`.
fn slug(command: &str) -> String {
    let s: String = command.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let s: Vec<&str> = s.split('-').filter(|w| !w.is_empty()).take(4).collect();
    if s.is_empty() { "output".to_string() } else { s.join("-").chars().take(40).collect() }
}

fn prune(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let now = std::time::SystemTime::now();
    for e in entries.flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "log") && e.metadata().and_then(|m| m.modified()).ok().and_then(|t| now.duration_since(t).ok()).is_some_and(|age| age > KEEP_FOR) {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// The digest part of the note: where the whole output is and what in it looks like trouble.
pub fn digest(full: &FullOutput) -> String {
    let size = if full.bytes >= 1024 * 1024 { format!("{:.1} MB", full.bytes as f64 / 1_048_576.0) } else { format!("{} KB", full.bytes.div_ceil(1024)) };
    let capped = if full.capped { " (cut at 50 MB)" } else { "" };
    let mut out = format!(
        "It printed {} lines ({size}); only the end is shown below. The whole output is in `{}`{capped}: read it (or search it) for anything not shown here.",
        full.lines, full.path
    );
    if !full.notable.is_empty() {
        let of = if full.notable_total > full.notable.len() { format!(", the first {} of {}", full.notable.len(), full.notable_total) } else { String::new() };
        out.push_str(&format!("\nLines that look like errors or warnings, from anywhere in it{of}:\n```\n{}\n```", full.notable.join("\n")));
    }
    if !full.head.is_empty() {
        out.push_str(&format!("\nIts first lines:\n```\n{}\n```", full.head.join("\n")));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("jev-full-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_short_output_leaves_no_file() {
        let dir = scratch("short");
        let mut k = Keeper::new(&dir);
        k.push("ok\n", "true");
        assert!(k.finish().is_none());
        assert!(!dir.join(".jev").exists());
    }

    #[test]
    fn a_long_output_is_kept_whole_with_its_notable_lines() {
        let dir = scratch("long");
        let mut k = Keeper::new(&dir);
        let mut all = String::new();
        for i in 0..1000 {
            let line = if i == 3 { "error[E0308]: mismatched types\n".to_string() } else if i == 700 { "warning: unused variable\n".to_string() } else { format!("line {i}\n") };
            all.push_str(&line);
            k.push(&line, "cargo build --all");
        }
        let full = k.finish().unwrap();
        assert_eq!((full.lines, full.bytes), (1000, all.len() as u64));
        assert!(full.path.starts_with(".jev/outputs/") && full.path.ends_with("-cargo-build-all.log"), "{}", full.path);
        assert_eq!(std::fs::read_to_string(dir.join(&full.path)).unwrap(), all, "the file is the whole output");
        assert_eq!(full.notable, ["error[E0308]: mismatched types", "warning: unused variable"]);
        assert_eq!(full.head.len(), HEAD_LINES);
        assert_eq!(std::fs::read_to_string(dir.join(".jev/outputs/.gitignore")).unwrap(), "*\n");
        let text = digest(&full);
        assert!(text.contains("It printed 1000 lines") && text.contains(&full.path) && text.contains("mismatched types") && text.contains("line 0"), "{text}");
    }
}
