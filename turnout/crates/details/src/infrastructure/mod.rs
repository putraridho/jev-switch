//! Live `jev-usage-core` snapshot mapper and exact design fixtures for `DetailsPane` and `Review changes`.

use jev_usage_core::ipc::{MeterView, ProviderKey, ProviderView, UsageView};
use turnout_kit::ProviderMark;

use crate::domain::{
    ChangedFileEntry, DetailsSidebar, DiffFile, DiffItem, DiffLineKind, FileStatus, ReviewChangesModel,
    TestRunSummary, UsageEntry,
};

/// Default `DetailsPane` fixture from `Turnout.tsx`.
pub fn default_details() -> DetailsSidebar {
    DetailsSidebar {
        usage_title: "Usage".into(),
        usage_meta: String::new(),
        usage_open: true,
        usage: vec![
            UsageEntry::Meter {
                provider: ProviderMark::Claude,
                label: "Claude".into(),
                note: "resets 6 PM".into(),
                percent: 84,
                sub_note: None,
            },
            UsageEntry::Meter {
                provider: ProviderMark::Codex,
                label: "Codex".into(),
                note: "resets Fri".into(),
                percent: 41,
                sub_note: None,
            },
        ],
        workers_meta: Some("none".into()),
        files_meta: Some("2 changed".into()),
    }
}

/// `DetailsPane` fixture for screen `3.5 · Orchestrating helpers` (`Workers: 4`).
pub fn orchestrating_details() -> DetailsSidebar {
    let mut d = default_details();
    d.workers_meta = Some("4".into());
    d
}

/// `DetailsPane` fixture for screen `1.2 · Session open in the terminal too`.
pub fn shared_terminal_details() -> DetailsSidebar {
    DetailsSidebar {
        usage_title: "Models and usage".into(),
        usage_meta: "resets in 2h".into(),
        usage_open: true,
        usage: vec![
            UsageEntry::Meter {
                provider: ProviderMark::Claude,
                label: "Claude".into(),
                note: "Max 5x".into(),
                percent: 84,
                sub_note: Some("Past your 80% line, so new work goes to Codex".into()),
            },
            UsageEntry::Meter {
                provider: ProviderMark::Codex,
                label: "Codex".into(),
                note: "Plus · in use".into(),
                percent: 26,
                sub_note: None,
            },
            UsageEntry::Row {
                label: "Antigravity".into(),
                note: "Free".into(),
                percent: Some(10),
                value: String::new(),
                action: String::new(),
            },
            UsageEntry::Row {
                label: "DeepSeek".into(),
                note: "pay as you go".into(),
                percent: None,
                value: "$18.40".into(),
                action: String::new(),
            },
            UsageEntry::Row {
                label: "Grok".into(),
                note: String::new(),
                percent: None,
                value: String::new(),
                action: "Set up".into(),
            },
        ],
        workers_meta: None,
        files_meta: None,
    }
}

/// Complete fixture for screen `6.1 · Review changes`.
pub fn review_changes_fixture() -> ReviewChangesModel {
    let line = |kind: DiffLineKind, old_no: &str, new_no: &str, text: &str, marked: bool| DiffItem::Line {
        kind,
        old_no: old_no.into(),
        new_no: new_no.into(),
        text: text.into(),
        marked,
    };
    ReviewChangesModel {
        title: "Changes".into(),
        sub: "Made by Codex in this session · not committed yet".into(),
        view_mode: "Unified".into(),
        commit_label: "Commit 2 files".into(),
        files: vec![
            DiffFile {
                path: "src/parser.rs".into(),
                add: 4,
                del: 1,
                is_new: false,
                open: true,
                items: vec![
                    DiffItem::Hunk("@@ fn parse(input: &str)".into()),
                    line(DiffLineKind::Context, "41", "41", "pub fn parse(input: &str) -> Result<Ast, ParseError> {", false),
                    line(DiffLineKind::Del, "42", "", "    let tokens = lex(input).expect(\"input\");", false),
                    line(DiffLineKind::Add, "", "42", "    if input.trim().is_empty() {", false),
                    line(DiffLineKind::Add, "", "43", "        return Err(ParseError::EmptyInput);", false),
                    line(DiffLineKind::Add, "", "44", "    }", false),
                    line(DiffLineKind::Add, "", "45", "    let tokens = lex(input)?;", true),
                    DiffItem::LineNote {
                        title: "Ask Codex about line 45".into(),
                        text: "Keep the lexer's own error message here instead of passing it straight up".into(),
                        action: "Send to Codex".into(),
                    },
                    line(DiffLineKind::Context, "43", "46", "    let mut p = Parser::new(tokens);", false),
                    line(DiffLineKind::Context, "44", "47", "    p.program()", false),
                    line(DiffLineKind::Context, "45", "48", "}", false),
                ],
            },
            DiffFile {
                path: "tests/empty.rs".into(),
                add: 17,
                del: 0,
                is_new: true,
                open: true,
                items: vec![
                    line(DiffLineKind::Add, "", "1", "use parser::{parse, ParseError};", false),
                    line(DiffLineKind::Add, "", "2", " ", false),
                    line(DiffLineKind::Add, "", "3", "#[test]", false),
                    line(DiffLineKind::Add, "", "4", "fn blank_input_is_an_error() {", false),
                    line(DiffLineKind::Add, "", "5", "    assert_eq!(parse(\"\"), Err(ParseError::EmptyInput));", false),
                    line(DiffLineKind::Add, "", "6", "}", false),
                    DiffItem::More("Show 11 more lines".into()),
                ],
            },
        ],
        side_files: vec![
            ChangedFileEntry { name: "parser.rs".into(), dir: "src/".into(), status: FileStatus::Modified, add: 4, del: 1, selected: true },
            ChangedFileEntry { name: "empty.rs".into(), dir: "tests/".into(), status: FileStatus::Added, add: 17, del: 0, selected: false },
        ],
        side_meta: "2".into(),
        side_note: "Nothing is committed until you choose Commit. The terminal shows the same changes.".into(),
        test_summary: Some(TestRunSummary {
            label: "Tests".into(),
            command: "cargo test -p parser".into(),
            result: "14 passed".into(),
            passed: true,
            note: "Ran 6:47 PM, after you allowed it".into(),
        }),
    }
}

/// Maps live `jev-usage-core` `ProviderView` readings into `DetailsSidebar`.
pub fn details_from_providers(providers: &[ProviderView]) -> DetailsSidebar {
    let mut usage = Vec::new();
    for pv in providers.iter().filter(|p| p.enabled) {
        let (label, mark) = match pv.provider {
            ProviderKey::Claude => ("Claude", Some(ProviderMark::Claude)),
            ProviderKey::Codex => ("Codex", Some(ProviderMark::Codex)),
            ProviderKey::Antigravity => ("Antigravity", None),
            ProviderKey::DeepSeek => ("DeepSeek", None),
            ProviderKey::Grok => ("Grok", None),
        };
        let reading = match &pv.usage {
            UsageView::Known { reading } | UsageView::Stale { reading, .. } => Some(reading),
            _ => None,
        };
        if let Some(r) = reading {
            let plan = r.plan.as_ref().map(|p| p.as_str().to_owned()).unwrap_or_default();
            let max_pct = r
                .meters
                .iter()
                .filter_map(|m| match m {
                    MeterView::Window { used_bp, .. } => Some((used_bp / 100).min(100) as u8),
                    MeterView::Balance { .. } => None,
                })
                .max();
            let balance = r.meters.iter().find_map(|m| match m {
                MeterView::Balance { total_micros, .. } => Some(format!("${:.2}", (*total_micros as f64) / 1_000_000.0)),
                MeterView::Window { .. } => None,
            });
            if let (Some(m), Some(pct)) = (mark, max_pct) {
                usage.push(UsageEntry::Meter { provider: m, label: label.into(), note: plan, percent: pct, sub_note: None });
            } else {
                usage.push(UsageEntry::Row {
                    label: label.into(),
                    note: plan,
                    percent: max_pct,
                    value: balance.unwrap_or_default(),
                    action: String::new(),
                });
            }
        } else if matches!(pv.usage, UsageView::NotConfigured { .. }) {
            usage.push(UsageEntry::Row {
                label: label.into(),
                note: String::new(),
                percent: None,
                value: String::new(),
                action: "Set up".into(),
            });
        }
    }
    DetailsSidebar {
        usage_title: "Usage".into(),
        usage_meta: String::new(),
        usage_open: true,
        usage,
        workers_meta: Some("none".into()),
        files_meta: Some("0 changed".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn review_changes_fixture_includes_two_files_and_line_note() {
        let model = review_changes_fixture();
        assert_eq!(model.files.len(), 2);
        assert_eq!(model.side_files.len(), 2);
        assert!(model.files[0].items.iter().any(|i| matches!(i, DiffItem::LineNote { .. })));
    }
}
