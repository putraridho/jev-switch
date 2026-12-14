//! Pure Turnout details sidebar (`Usage`, `Workers`, `Files`) and unified diff (`6.1 · Review changes`) domain models.

use turnout_kit::ProviderMark;

/// One labeled usage window bar (`5h`, `7d`, `30d`, or a provider-named bucket).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageWindowBar {
    /// Short window label (`5h`, `7d`, `30d`, etc.).
    pub window: String,
    /// Used percentage (`0..=100`).
    pub percent: u8,
}

/// One row inside the open `Usage` / `Models and usage` section of `DetailsPane`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UsageEntry {
    /// Branded provider percentage meter (`UsageBar`) with optional explanation note underneath (`TurnoutPaneNote`).
    Meter {
        /// Provider logo mark.
        provider: ProviderMark,
        /// Provider label (`Claude`, `Codex`).
        label: String,
        /// Trailing reset/plan note (`resets 6 PM`, `Max 5x`).
        note: String,
        /// Used percentage (`0..=100`).
        percent: u8,
        /// Optional routing threshold note below the bar.
        sub_note: Option<String>,
    },
    /// Unmarked provider usage/balance/setup row (`TurnoutUsageRow`).
    Row {
        /// Provider label (`Antigravity`, `DeepSeek`, `Grok`).
        label: String,
        /// Optional plan note (`Free`, `pay as you go`).
        note: String,
        /// Optional percentage meter (`Some(10)`).
        percent: Option<u8>,
        /// Optional monetary balance (`$18.40`).
        value: String,
        /// Optional setup link (`Set up`).
        action: String,
    },
    /// Live branded provider with explicit per-window (`5h`, `7d`, etc.) meters, balance, or setup action.
    Provider {
        /// Provider brand mark.
        provider: ProviderMark,
        /// Provider display name.
        label: String,
        /// Optional plan or status note (`Max 5x`, `free`, `stale`).
        note: String,
        /// Ordered window bars (`5h`, `7d`, etc.).
        windows: Vec<UsageWindowBar>,
        /// Optional monetary balance (`$18.40`, `$-0.26`).
        value: String,
        /// Optional setup action (`Set up`).
        action: String,
    },
}

/// Complete right `DetailsPane` state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DetailsSidebar {
    /// Usage section title (`Usage` or `Models and usage`).
    pub usage_title: String,
    /// Optional trailing usage header note (`resets in 2h`).
    pub usage_meta: String,
    /// Whether the usage section is expanded.
    pub usage_open: bool,
    /// Provider meters and balance rows.
    pub usage: Vec<UsageEntry>,
    /// `Some(meta)` draws the collapsed `Workers` section header (`none`, `4`).
    pub workers_meta: Option<String>,
    /// `Some(meta)` draws the collapsed `Files` section header (`2 changed`).
    pub files_meta: Option<String>,
}

/// Kind of line inside a unified diff hunk (`TurnoutDiffLine`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffLineKind {
    /// Unchanged context line.
    Context,
    /// Added line (`+`).
    Add,
    /// Deleted line (`−`).
    Del,
}

/// One visual row inside an expanded `TurnoutDiffFile`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiffItem {
    /// Hunk header (`@@ fn parse(input: &str)`).
    Hunk(String),
    /// Numbered diff line.
    Line {
        /// Context, addition or deletion.
        kind: DiffLineKind,
        /// Old line number text.
        old_no: String,
        /// New line number text.
        new_no: String,
        /// Monospace source text.
        text: String,
        /// Draws the `2 px` left focus mark when true.
        marked: bool,
    },
    /// Inline question composer opened beneath a diff line (`TurnoutLineNote`).
    LineNote {
        /// Note header (`Ask Codex about line 45`).
        title: String,
        /// Typed question text.
        text: String,
        /// Submit button label (`Send to Codex`).
        action: String,
    },
    /// Folded trailing lines indicator (`Show 11 more lines`).
    More(String),
}

/// One changed file card in `TurnoutDiffList`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffFile {
    /// Relative file path.
    pub path: String,
    /// Lines added.
    pub add: u32,
    /// Lines removed.
    pub del: u32,
    /// Shows the green `new` badge when true.
    pub is_new: bool,
    /// Whether the diff body is expanded.
    pub open: bool,
    /// Hunk, line, note and overflow rows.
    pub items: Vec<DiffItem>,
}

/// Git file modification letter (`M`, `A`, `D`) in `TurnoutChangedFile`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileStatus {
    /// Modified existing file (`M`).
    Modified,
    /// Newly added file (`A`).
    Added,
    /// Deleted file (`D`).
    Deleted,
}

impl FileStatus {
    /// Single-letter status code.
    pub const fn code(self) -> &'static str {
        match self {
            Self::Modified => "M",
            Self::Added => "A",
            Self::Deleted => "D",
        }
    }
}

/// One file row in the right-hand `Files` side pane of `6.1 · Review changes`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangedFileEntry {
    /// File basename (`parser.rs`).
    pub name: String,
    /// Parent folder (`src/`).
    pub dir: String,
    /// Modification status.
    pub status: FileStatus,
    /// Lines added.
    pub add: u32,
    /// Lines removed.
    pub del: u32,
    /// Highlighted active file.
    pub selected: bool,
}

/// Latest test-suite summary shown under the file list in `6.1 · Review changes`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestRunSummary {
    /// Section label (`Tests`).
    pub label: String,
    /// Test command (`cargo test -p parser`).
    pub command: String,
    /// Outcome summary (`14 passed`).
    pub result: String,
    /// Green when true, red when false.
    pub passed: bool,
    /// Timestamp/provenance note.
    pub note: String,
}

/// Complete model of screen `6.1 · Review changes` (center diff view + right `Files` pane).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewChangesModel {
    /// View serif title (`Changes`).
    pub title: String,
    /// View subtitle.
    pub sub: String,
    /// Selected diff layout (`Unified` or `Side by side`).
    pub view_mode: String,
    /// Primary commit button label (`Commit 2 files`).
    pub commit_label: String,
    /// Changed file diff cards.
    pub files: Vec<DiffFile>,
    /// Right-pane file summary rows.
    pub side_files: Vec<ChangedFileEntry>,
    /// Right-pane header count (`2`).
    pub side_meta: String,
    /// Right-pane footer note.
    pub side_note: String,
    /// Optional test run summary under the file list.
    pub test_summary: Option<TestRunSummary>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_status_codes_match_git_letters() {
        assert_eq!(FileStatus::Modified.code(), "M");
        assert_eq!(FileStatus::Added.code(), "A");
        assert_eq!(FileStatus::Deleted.code(), "D");
    }
}
