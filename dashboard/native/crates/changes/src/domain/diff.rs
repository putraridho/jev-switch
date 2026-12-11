//! One file's diff, read from git's unified format. Pure: it takes the text.
//!
//! The Waffle diff keeps rows on paper: a changed line carries a bar and a sign, so what the
//! view needs is each line's kind, both line numbers and its text, the unchanged runs between
//! hunks as folds with the enclosing signature, and the file's counts.

use std::sync::Arc;

/// What a diff line does to the file.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LineKind {
    /// Present before and after.
    Context,
    /// Only after.
    Added,
    /// Only before.
    Removed,
}

/// One line of a hunk.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DiffLine {
    /// What it does.
    pub kind: LineKind,
    /// Its number before the change (not for an added line).
    pub old: Option<u32>,
    /// Its number after the change (not for a removed line).
    pub new: Option<u32>,
    /// The code, without the sign.
    pub text: Arc<str>,
    /// Git marked it "No newline at end of file".
    pub no_newline: bool,
}

impl DiffLine {
    /// A comment line (`//`, `/*`, `*`, `# `): context comments are drawn faint.
    pub fn is_comment(&self) -> bool {
        let text = self.text.trim_start();
        text.starts_with("//") || text.starts_with("/*") || text == "*" || text.starts_with("* ") || text == "#" || text.starts_with("# ")
    }
}

/// A run of changed lines with their context.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Hunk {
    /// First line before the change.
    pub old_start: u32,
    /// First line after the change.
    pub new_start: u32,
    /// The enclosing signature git printed after the `@@` (empty when it found none).
    pub signature: Arc<str>,
    /// The lines.
    pub lines: Vec<DiffLine>,
}

/// What happened to the file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FileChange {
    /// Changed in place.
    Modified,
    /// Created.
    Added,
    /// Removed.
    Deleted,
    /// Moved, perhaps with edits; the old path.
    Renamed(String),
}

/// A file's diff.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FileDiff {
    /// Its path after the change (before it, for a deleted file).
    pub path: String,
    /// What happened to it.
    pub change: FileChange,
    /// Git can't show it as text; the size in bytes after the change when known.
    pub binary: Option<Option<u64>>,
    /// Lines added.
    pub added: u32,
    /// Lines removed.
    pub removed: u32,
    /// The hunks (none for a binary file, or when the diff was cut short).
    pub hunks: Vec<Hunk>,
    /// The hunks stop short: the file is past the size the parser keeps.
    pub cut: bool,
}

/// A diff with more changed lines than this shows collapsed, with "Show diff".
pub const LARGE_LINES: u32 = 1_500;

/// What the parser keeps of a diff.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Limits {
    /// Lines kept per file; the counts go on, the rest of the hunks are dropped.
    pub file_lines: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self { file_lines: 20_000 }
    }
}

impl FileDiff {
    /// Lines changed, both ways.
    pub fn changed(&self) -> u32 {
        self.added + self.removed
    }

    /// Past [`LARGE_LINES`]: collapsed until asked for.
    pub fn is_large(&self) -> bool {
        self.changed() > LARGE_LINES
    }

    /// The file's name without its folders.
    pub fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }

    /// The folders it is in, as the list writes them: no `crates/`, no `/src` ("approval/domain").
    pub fn short_dir(&self) -> String {
        short_dir(&self.path)
    }

    /// Its folders in full ("crates/approval/src/domain").
    pub fn dir(&self) -> &str {
        self.path.rsplit_once('/').map_or("", |(dir, _)| dir)
    }

    /// A number that changes when what the file's diff says changes (FNV-1a over the lines): a
    /// viewed mark holds only while it stays the same.
    pub fn fingerprint(&self) -> u64 {
        let mut hash = Fnv::new();
        hash.write(self.path.as_bytes());
        hash.write(&[self.added.min(255) as u8, self.removed.min(255) as u8]);
        for hunk in &self.hunks {
            for line in &hunk.lines {
                hash.write(&[match line.kind {
                    LineKind::Context => b' ',
                    LineKind::Added => b'+',
                    LineKind::Removed => b'-',
                }]);
                hash.write(line.text.as_bytes());
            }
        }
        hash.0
    }

    /// How many unchanged lines lie before each hunk (before the first: the lines above it;
    /// between two: the lines between them). Zero when the hunks touch.
    pub fn folds(&self) -> Vec<u32> {
        let mut seen = 0u32;
        self.hunks
            .iter()
            .map(|hunk| {
                let skipped = hunk.old_start.saturating_sub(1).saturating_sub(seen);
                seen = hunk.lines.iter().filter_map(|line| line.old).max().unwrap_or(hunk.old_start.saturating_sub(1)).max(seen);
                skipped
            })
            .collect()
    }

    /// The rows the view draws, in order: folds for what lies between hunks, then each hunk's lines.
    pub fn rows(&self) -> Vec<Row<'_>> {
        let mut rows = Vec::with_capacity(self.hunks.iter().map(|h| h.lines.len() + 1).sum());
        for (hunk, skipped) in self.hunks.iter().zip(self.folds()) {
            if skipped > 0 {
                rows.push(Row::Fold { lines: skipped, signature: &hunk.signature });
            }
            rows.extend(hunk.lines.iter().map(Row::Line));
        }
        rows
    }
}

/// One row of a file's diff.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Row<'a> {
    /// Unchanged lines left out, with the signature of what encloses them.
    Fold {
        /// How many.
        lines: u32,
        /// The enclosing signature.
        signature: &'a str,
    },
    /// A line.
    Line(&'a DiffLine),
}

/// "crates/approval/src/domain" as "approval/domain".
pub fn short_dir(path: &str) -> String {
    let dir = path.rsplit_once('/').map_or("", |(dir, _)| dir);
    let mut parts: Vec<&str> = dir.split('/').collect();
    if parts.first() == Some(&"crates") && parts.len() > 1 {
        parts.remove(0);
    }
    if let Some(at) = parts.iter().position(|part| *part == "src") {
        if at > 0 {
            parts.remove(at);
        }
    }
    parts.join("/")
}

struct Fnv(u64);

impl Fnv {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 ^= u64::from(*byte);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }
}

/// Reads git's unified diff (`git diff`, `git show`) into one [`FileDiff`] per file.
pub fn parse_unified(text: &str, limits: Limits) -> Vec<FileDiff> {
    let mut parser = Parser { limits, files: Vec::new(), file: None, hunk: None, old: 0, new: 0, kept: 0 };
    for line in text.lines() {
        parser.feed(line);
    }
    parser.finish()
}

struct Parser {
    limits: Limits,
    files: Vec<FileDiff>,
    file: Option<FileDiff>,
    hunk: Option<Hunk>,
    old: u32,
    new: u32,
    kept: usize,
}

impl Parser {
    fn feed(&mut self, line: &str) {
        if let Some(header) = line.strip_prefix("diff --git ") {
            self.close_file();
            self.file = Some(FileDiff {
                path: header_path(header),
                change: FileChange::Modified,
                binary: None,
                added: 0,
                removed: 0,
                hunks: Vec::new(),
                cut: false,
            });
            return;
        }
        let Some(file) = self.file.as_mut() else { return };
        let in_body = self.hunk.is_some() && (line.is_empty() || matches!(line.as_bytes().first(), Some(b' ' | b'+' | b'-' | b'\\')));
        if !in_body {
            // File header lines, or the start of the next hunk.
            if let Some(rest) = line.strip_prefix("@@ ") {
                self.open_hunk(rest);
            } else if line.starts_with("new file mode") {
                file.change = FileChange::Added;
            } else if line.starts_with("deleted file mode") {
                file.change = FileChange::Deleted;
            } else if let Some(from) = line.strip_prefix("rename from ") {
                file.change = FileChange::Renamed(unquote(from));
            } else if let Some(to) = line.strip_prefix("rename to ") {
                file.path = unquote(to);
            } else if let Some(path) = line.strip_prefix("+++ ") {
                if path != "/dev/null" {
                    file.path = strip_side(&unquote(path)).to_owned();
                }
            } else if let Some(path) = line.strip_prefix("--- ") {
                if path == "/dev/null" {
                    file.change = FileChange::Added;
                } else if matches!(file.change, FileChange::Deleted) {
                    file.path = strip_side(&unquote(path)).to_owned();
                }
            } else if line.starts_with("Binary files ") || line.starts_with("GIT binary patch") {
                file.binary = Some(None);
            }
            return;
        }
        self.body(line);
    }

    fn open_hunk(&mut self, rest: &str) {
        self.close_hunk();
        // "-68,13 +68,19 @@ signature"
        let mut parts = rest.splitn(2, " @@");
        let ranges = parts.next().unwrap_or_default();
        let signature = parts.next().unwrap_or_default().trim();
        let (mut old_start, mut new_start) = (1, 1);
        for range in ranges.split(' ') {
            let number = |range: &str| range.split(',').next().and_then(|n| n.parse::<u32>().ok());
            if let Some(old) = range.strip_prefix('-') {
                old_start = number(old).unwrap_or(1);
            } else if let Some(new) = range.strip_prefix('+') {
                new_start = number(new).unwrap_or(1);
            }
        }
        self.old = old_start;
        self.new = new_start;
        self.hunk = Some(Hunk { old_start, new_start, signature: signature.into(), lines: Vec::new() });
    }

    fn body(&mut self, line: &str) {
        let (Some(file), Some(hunk)) = (self.file.as_mut(), self.hunk.as_mut()) else { return };
        // Some tools strip the space of an empty context line.
        let (sign, text) = if line.is_empty() { (" ", "") } else { line.split_at(1) };
        if sign == "\\" {
            if let Some(last) = hunk.lines.last_mut() {
                last.no_newline = true;
            }
            return;
        }
        let kind = match sign {
            "+" => LineKind::Added,
            "-" => LineKind::Removed,
            _ => LineKind::Context,
        };
        let (old, new) = match kind {
            LineKind::Context => (Some(self.old), Some(self.new)),
            LineKind::Added => (None, Some(self.new)),
            LineKind::Removed => (Some(self.old), None),
        };
        if old.is_some() {
            self.old += 1;
        }
        if new.is_some() {
            self.new += 1;
        }
        match kind {
            LineKind::Added => file.added += 1,
            LineKind::Removed => file.removed += 1,
            LineKind::Context => {}
        }
        if self.kept < self.limits.file_lines {
            self.kept += 1;
            hunk.lines.push(DiffLine { kind, old, new, text: text.into(), no_newline: false });
        } else {
            file.cut = true;
        }
    }

    fn close_hunk(&mut self) {
        if let (Some(file), Some(hunk)) = (self.file.as_mut(), self.hunk.take()) {
            if !hunk.lines.is_empty() {
                file.hunks.push(hunk);
            }
        }
    }

    fn close_file(&mut self) {
        self.close_hunk();
        self.kept = 0;
        if let Some(file) = self.file.take() {
            self.files.push(file);
        }
    }

    fn finish(mut self) -> Vec<FileDiff> {
        self.close_file();
        self.files
    }
}

/// The path of a `diff --git a/x b/x` header: both sides are the same unless the file moved,
/// when a `rename to` line corrects it. A path with spaces splits at the middle `" b/"`.
fn header_path(header: &str) -> String {
    let header = header.trim();
    if let Some(rest) = header.strip_prefix('"') {
        // "a/x" "b/x"
        if let Some((_, second)) = rest.split_once("\" \"") {
            return strip_side(&unquote(&format!("\"{}", second.trim_end_matches('"')))).to_owned();
        }
    }
    let middle = header.len() / 2;
    if header.is_char_boundary(middle) && header.get(middle..middle + 1) == Some(" ") {
        let (first, second) = (&header[..middle], &header[middle + 1..]);
        if strip_side(first) == strip_side(second) {
            return strip_side(second).to_owned();
        }
    }
    header.rsplit_once(" b/").map_or_else(|| header.to_owned(), |(_, path)| path.to_owned())
}

/// `a/x` and `b/x` as `x`.
fn strip_side(path: &str) -> &str {
    path.strip_prefix("a/").or_else(|| path.strip_prefix("b/")).unwrap_or(path)
}

/// A path as git quotes it (`"a\tb"`, octal escapes for bytes), or as it is.
pub fn unquote(path: &str) -> String {
    let path = path.trim_end_matches('\t');
    let Some(inner) = path.strip_prefix('"').and_then(|p| p.strip_suffix('"')) else {
        return path.to_owned();
    };
    let mut bytes = Vec::with_capacity(inner.len());
    let mut chars = inner.bytes().peekable();
    while let Some(byte) = chars.next() {
        if byte != b'\\' {
            bytes.push(byte);
            continue;
        }
        match chars.next() {
            Some(b'n') => bytes.push(b'\n'),
            Some(b't') => bytes.push(b'\t'),
            Some(b'"') => bytes.push(b'"'),
            Some(b'\\') => bytes.push(b'\\'),
            Some(digit @ b'0'..=b'7') => {
                let mut value = u32::from(digit - b'0');
                for _ in 0..2 {
                    match chars.peek() {
                        Some(next @ b'0'..=b'7') => {
                            value = value * 8 + u32::from(next - b'0');
                            chars.next();
                        }
                        _ => break,
                    }
                }
                bytes.push((value & 0xff) as u8);
            }
            Some(other) => bytes.push(other),
            None => {}
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODIFIED: &str = "\
diff --git a/crates/approval/src/domain/permission_rule.rs b/crates/approval/src/domain/permission_rule.rs
index 1111111..2222222 100644
--- a/crates/approval/src/domain/permission_rule.rs
+++ b/crates/approval/src/domain/permission_rule.rs
@@ -68,4 +68,5 @@ pub fn allowed_by(rules: &[String]) -> bool
     if tool != \"Bash\" {
-        return false;
+        return true;
+        // always
     }
     let x = 1;
@@ -90,2 +91,2 @@ fn other()
-    old
+    new
     end
";

    #[test]
    fn a_modified_file_has_counts_hunks_and_numbered_lines() {
        let files = parse_unified(MODIFIED, Limits::default());
        assert_eq!(files.len(), 1);
        let file = &files[0];
        assert_eq!(file.path, "crates/approval/src/domain/permission_rule.rs");
        assert_eq!((file.added, file.removed), (3, 2));
        assert_eq!(file.change, FileChange::Modified);
        assert_eq!(file.hunks.len(), 2);
        assert_eq!(&*file.hunks[0].signature, "pub fn allowed_by(rules: &[String]) -> bool");
        let lines = &file.hunks[0].lines;
        assert_eq!((lines[0].old, lines[0].new), (Some(68), Some(68)));
        assert_eq!((lines[1].kind, lines[1].old, lines[1].new), (LineKind::Removed, Some(69), None));
        assert_eq!((lines[2].kind, lines[2].old, lines[2].new), (LineKind::Added, None, Some(69)));
        assert_eq!(lines[3].new, Some(70));
        assert_eq!((lines[4].old, lines[4].new), (Some(70), Some(71)));
        assert_eq!(file.name(), "permission_rule.rs");
        assert_eq!(file.short_dir(), "approval/domain");
        assert_eq!(file.dir(), "crates/approval/src/domain");
    }

    #[test]
    fn unchanged_runs_become_folds_with_the_signature() {
        let files = parse_unified(MODIFIED, Limits::default());
        let rows = files[0].rows();
        assert_eq!(rows[0], Row::Fold { lines: 67, signature: "pub fn allowed_by(rules: &[String]) -> bool" });
        // Between the hunks: the first ends at old line 71, the second starts at 90.
        let second = rows.iter().filter(|row| matches!(row, Row::Fold { .. })).nth(1);
        assert_eq!(second, Some(&Row::Fold { lines: 18, signature: "fn other()" }));
        assert_eq!(rows.len(), 11);
    }

    #[test]
    fn a_new_file_is_added_and_a_deleted_one_deleted() {
        let text = "\
diff --git a/new.rs b/new.rs
new file mode 100644
index 0000000..3333333
--- /dev/null
+++ b/new.rs
@@ -0,0 +1,2 @@
+one
+two
diff --git a/gone.rs b/gone.rs
deleted file mode 100644
index 4444444..0000000
--- a/gone.rs
+++ /dev/null
@@ -1,3 +0,0 @@
-a
-b
-c
";
        let files = parse_unified(text, Limits::default());
        assert_eq!((files[0].path.as_str(), files[0].change.clone(), files[0].added), ("new.rs", FileChange::Added, 2));
        assert_eq!((files[1].path.as_str(), files[1].change.clone(), files[1].removed), ("gone.rs", FileChange::Deleted, 3));
    }

    #[test]
    fn a_renamed_file_keeps_both_paths() {
        let text = "\
diff --git a/audit_scan.rs b/audit_flat.rs
similarity index 90%
rename from audit_scan.rs
rename to audit_flat.rs
index 5555555..6666666 100644
--- a/audit_scan.rs
+++ b/audit_flat.rs
@@ -1,2 +1,2 @@
-let a = 1;
+let a = 2;
 keep
";
        let files = parse_unified(text, Limits::default());
        assert_eq!(files[0].path, "audit_flat.rs");
        assert_eq!(files[0].change, FileChange::Renamed("audit_scan.rs".into()));
        assert_eq!((files[0].added, files[0].removed), (1, 1));
    }

    #[test]
    fn a_pure_rename_has_no_hunks() {
        let text = "diff --git a/a.rs b/b.rs\nsimilarity index 100%\nrename from a.rs\nrename to b.rs\n";
        let files = parse_unified(text, Limits::default());
        assert_eq!(files[0].change, FileChange::Renamed("a.rs".into()));
        assert!(files[0].hunks.is_empty());
        assert_eq!(files[0].path, "b.rs");
    }

    #[test]
    fn a_binary_file_has_no_lines() {
        let text = "diff --git a/icon.png b/icon.png\nnew file mode 100644\nindex 0000000..7777777\nBinary files /dev/null and b/icon.png differ\n";
        let files = parse_unified(text, Limits::default());
        assert_eq!(files[0].binary, Some(None));
        assert_eq!(files[0].change, FileChange::Added);
        assert!(files[0].hunks.is_empty());
    }

    #[test]
    fn no_newline_at_end_of_file_marks_the_line_before() {
        let text = "diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -1 +1 @@\n-old\n\\ No newline at end of file\n+new\n\\ No newline at end of file\n";
        let files = parse_unified(text, Limits::default());
        let lines = &files[0].hunks[0].lines;
        assert_eq!(lines.len(), 2);
        assert!(lines[0].no_newline && lines[1].no_newline);
        assert_eq!((files[0].added, files[0].removed), (1, 1));
    }

    #[test]
    fn a_plus_inside_the_code_is_not_a_header() {
        let text = "diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -1,2 +1,2 @@\n-+++ not a header\n+--- also not\n keep\n";
        let files = parse_unified(text, Limits::default());
        assert_eq!((files[0].added, files[0].removed), (1, 1));
        assert_eq!(files[0].path, "f");
    }

    #[test]
    fn quoted_paths_are_read() {
        assert_eq!(unquote("\"a\\tb\\\"c\\\\d\""), "a\tb\"c\\d");
        assert_eq!(unquote("\"caf\\303\\251.rs\""), "café.rs");
        assert_eq!(unquote("plain.rs"), "plain.rs");
        let text = "diff --git \"a/sp ace.rs\" \"b/sp ace.rs\"\n--- \"a/sp ace.rs\"\n+++ \"b/sp ace.rs\"\n@@ -1 +1 @@\n-a\n+b\n";
        assert_eq!(parse_unified(text, Limits::default())[0].path, "sp ace.rs");
    }

    #[test]
    fn a_path_with_a_space_is_read_from_the_header() {
        let text = "diff --git a/my file.rs b/my file.rs\nindex 1..2 100644\n--- a/my file.rs\n+++ b/my file.rs\n@@ -1 +1 @@\n-a\n+b\n";
        assert_eq!(parse_unified(text, Limits::default())[0].path, "my file.rs");
        assert_eq!(header_path("a/my file.rs b/my file.rs"), "my file.rs");
    }

    #[test]
    fn a_huge_file_keeps_its_counts_and_says_it_was_cut() {
        let mut text = String::from("diff --git a/big b/big\n--- a/big\n+++ b/big\n@@ -0,0 +1,50 @@\n");
        for n in 0..50 {
            text.push_str(&format!("+line {n}\n"));
        }
        let files = parse_unified(&text, Limits { file_lines: 10 });
        assert_eq!(files[0].added, 50);
        assert_eq!(files[0].hunks[0].lines.len(), 10);
        assert!(files[0].cut);
    }

    #[test]
    fn large_means_over_fifteen_hundred_changed_lines() {
        let mut file = parse_unified(MODIFIED, Limits::default()).remove(0);
        assert!(!file.is_large());
        file.added = 1_500;
        file.removed = 1;
        assert!(file.is_large());
    }

    #[test]
    fn the_fingerprint_follows_the_content() {
        let one = parse_unified(MODIFIED, Limits::default()).remove(0);
        let same = parse_unified(MODIFIED, Limits::default()).remove(0);
        let other = parse_unified(&MODIFIED.replace("return true;", "return maybe;"), Limits::default()).remove(0);
        assert_eq!(one.fingerprint(), same.fingerprint());
        assert_ne!(one.fingerprint(), other.fingerprint());
    }

    #[test]
    fn comments_are_told_from_code() {
        let line = |text: &str| DiffLine { kind: LineKind::Context, old: Some(1), new: Some(1), text: text.into(), no_newline: false };
        assert!(line("    /// docs").is_comment());
        assert!(line("// x").is_comment());
        assert!(line(" * item").is_comment());
        assert!(line("# python comment").is_comment());
        assert!(!line("#[derive(Debug)]").is_comment());
        assert!(!line("let x = 1; // trailing").is_comment());
    }

    #[test]
    fn short_dirs_drop_crates_and_src() {
        assert_eq!(short_dir("crates/approval/src/interface/server.rs"), "approval/interface");
        assert_eq!(short_dir("src/main.rs"), "src");
        assert_eq!(short_dir("README.md"), "");
        assert_eq!(short_dir("crates/backend/tests/perf.rs"), "backend/tests");
    }
}
