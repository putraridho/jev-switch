//! Live `jev-usage-core` snapshot mapper and exact design fixtures for `DetailsPane` and `Review changes`.

use jev_usage_core::assess::Phase;
use jev_usage_core::ipc::{MeterView, ProviderKey, ProviderView, UsageView, WindowKind};
use turnout_kit::ProviderMark;

use crate::domain::{
    ChangedFileEntry, DetailsSidebar, DiffFile, DiffItem, DiffLineKind, FileStatus, ReviewChangesModel,
    TestRunSummary, UsageEntry, UsageWindowBar,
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

fn window_short_label(kind: &WindowKind) -> String {
    match kind {
        WindowKind::FiveHour => "5h".to_owned(),
        WindowKind::SevenDay => "7d".to_owned(),
        WindowKind::Monthly => "30d".to_owned(),
        WindowKind::Rolling { minutes } => {
            if *minutes % 1440 == 0 {
                format!("{}d", minutes / 1440)
            } else if *minutes % 60 == 0 {
                format!("{}h", minutes / 60)
            } else {
                format!("{minutes}m")
            }
        }
        WindowKind::Named { label } => label.as_str().to_owned(),
    }
}

/// Maps live `jev-usage-core` `ProviderView` readings into `DetailsSidebar`, overlaying any newer
/// non-expired `5h` / `7d` readings from `jev-code`'s `plan-usage.json`.
pub fn details_from_providers(providers: &[ProviderView]) -> DetailsSidebar {
    let now_s = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let plan_map = load_plan_usage_file(now_s);
    let mut usage = Vec::new();
    let mut soonest_reset: Option<u64> = None;

    for pv in providers.iter().filter(|p| p.enabled) {
        let (label, mark, plan_key) = match pv.provider {
            ProviderKey::Claude => ("Claude", ProviderMark::Claude, "claude"),
            ProviderKey::Codex => ("Codex", ProviderMark::Codex, "codex"),
            ProviderKey::Antigravity => ("Antigravity", ProviderMark::Antigravity, "antigravity"),
            ProviderKey::DeepSeek => ("DeepSeek", ProviderMark::DeepSeek, "deepseek"),
            ProviderKey::Grok => ("Grok", ProviderMark::Grok, "grok"),
        };
        let (reading, is_stale) = match &pv.usage {
            UsageView::Known { reading } => (Some(reading), false),
            UsageView::Stale { reading, .. } => (Some(reading), true),
            _ => (None, false),
        };
        let plan_override = plan_map.get(plan_key);
        if reading.is_some() || plan_override.is_some() {
            let mut plan = reading
                .and_then(|r| r.plan.as_ref().map(|p| p.as_str().to_owned()))
                .unwrap_or_default();
            if is_stale && plan_override.is_none() {
                plan = if plan.is_empty() {
                    "stale".to_owned()
                } else {
                    format!("{plan} · stale")
                };
            }
            let mut windows: Vec<UsageWindowBar> = if let Some(ov) = plan_override {
                for &r_at in &ov.resets {
                    if r_at > now_s {
                        soonest_reset = Some(soonest_reset.map_or(r_at, |cur| cur.min(r_at)));
                    }
                }
                ov.windows.clone()
            } else if let Some(r) = reading {
                r.meters
                    .iter()
                    .filter_map(|m| match m {
                        MeterView::Window { window, used_bp, phase, resets_at, .. } => {
                            if let Some(at) = resets_at {
                                if *at > now_s {
                                    soonest_reset = Some(soonest_reset.map_or(*at, |cur| cur.min(*at)));
                                }
                            }
                            Some(UsageWindowBar {
                                window: window_short_label(window),
                                percent: if *phase == Phase::Elapsed {
                                    0
                                } else {
                                    (used_bp / 100).min(100) as u8
                                },
                            })
                        }
                        MeterView::Balance { .. } => None,
                    })
                    .collect()
            } else {
                Vec::new()
            };
            windows.sort_by_key(|w| match w.window.as_str() {
                "5h" => 0_u8,
                "7d" => 1,
                "30d" => 2,
                _ => 3,
            });
            let balance = reading.and_then(|r| {
                r.meters.iter().find_map(|m| match m {
                    MeterView::Balance { total_micros, .. } => {
                        let dollars = (*total_micros as f64) / 1_000_000.0;
                        Some(if dollars < 0.0 {
                            format!("-${:.2}", dollars.abs())
                        } else {
                            format!("${dollars:.2}")
                        })
                    }
                    MeterView::Window { .. } => None,
                })
            });
            usage.push(UsageEntry::Provider {
                provider: mark,
                label: label.into(),
                note: plan,
                windows,
                value: balance.unwrap_or_default(),
                action: String::new(),
            });
        } else if matches!(pv.usage, UsageView::NotConfigured { .. }) {
            usage.push(UsageEntry::Provider {
                provider: mark,
                label: label.into(),
                note: String::new(),
                windows: Vec::new(),
                value: String::new(),
                action: "Set up".into(),
            });
        }
    }
    let usage_meta = soonest_reset
        .filter(|&t| t > now_s)
        .map(|t| format!("resets in {}", format_countdown(t - now_s)))
        .unwrap_or_default();
    DetailsSidebar {
        usage_title: "Models and usage".into(),
        usage_meta,
        usage_open: true,
        usage,
        workers_meta: Some("none".into()),
        files_meta: Some("0 changed".into()),
    }
}

#[derive(Clone, Debug)]
struct PlanOverride {
    windows: Vec<UsageWindowBar>,
    resets: Vec<u64>,
}

fn format_countdown(secs: u64) -> String {
    let mins = secs / 60;
    if mins < 1 {
        return "<1m".to_owned();
    }
    let hours = mins / 60;
    if hours < 1 {
        return format!("{mins}m");
    }
    if hours < 48 {
        let rem_m = mins % 60;
        return if rem_m == 0 {
            format!("{hours}h")
        } else {
            format!("{hours}h {rem_m:02}m")
        };
    }
    let days = hours / 24;
    let rem_h = hours % 24;
    format!("{days}d {rem_h}h")
}

fn plan_window_short(raw: &str) -> String {
    match raw {
        "five_hour" => "5h".to_owned(),
        "seven_day" => "7d".to_owned(),
        other => {
            if let Some(m_str) = other.strip_suffix('m') {
                if let Ok(mins) = m_str.parse::<u64>() {
                    if mins > 0 && mins % 1440 == 0 {
                        return format!("{}d", mins / 1440);
                    }
                    if mins > 0 && mins % 60 == 0 {
                        return format!("{}h", mins / 60);
                    }
                }
            }
            other.to_owned()
        }
    }
}

fn default_plan_usage_path() -> Option<std::path::PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_STATE_HOME") {
        if !xdg.trim().is_empty() {
            return Some(std::path::PathBuf::from(xdg).join("jev-router").join("plan-usage.json"));
        }
    }
    let home = std::env::var("HOME").ok()?;
    Some(
        std::path::PathBuf::from(home)
            .join(".local")
            .join("state")
            .join("jev-router")
            .join("plan-usage.json"),
    )
}

fn load_plan_usage_file(now_s: u64) -> std::collections::HashMap<String, PlanOverride> {
    let Some(path) = default_plan_usage_path() else {
        return std::collections::HashMap::new();
    };
    let Ok(text) = std::fs::read_to_string(path) else {
        return std::collections::HashMap::new();
    };
    parse_plan_usage_json(&text, now_s)
}

fn parse_plan_usage_json(text: &str, now_s: u64) -> std::collections::HashMap<String, PlanOverride> {
    let mut out = std::collections::HashMap::new();
    let mut cursor = JsonCursor::new(text);
    let Some(JsonVal::Obj(root)) = cursor.parse_value() else {
        return out;
    };
    for (provider, val) in root {
        let JsonVal::Obj(fields) = val else {
            continue;
        };
        let mut windows = Vec::new();
        let mut resets = Vec::new();
        collect_plan_window(&fields, now_s, &mut windows, &mut resets);
        if let Some((_, JsonVal::Obj(other))) = fields.iter().find(|(k, _)| k == "other") {
            collect_plan_window(other, now_s, &mut windows, &mut resets);
        }
        if !windows.is_empty() {
            out.insert(provider, PlanOverride { windows, resets });
        }
    }
    out
}

fn collect_plan_window(
    fields: &[(String, JsonVal)],
    now_s: u64,
    windows: &mut Vec<UsageWindowBar>,
    resets: &mut Vec<u64>,
) {
    let window = fields.iter().find_map(|(k, v)| match (k.as_str(), v) {
        ("window", JsonVal::Str(s)) => Some(s.as_str()),
        _ => None,
    });
    let util = fields.iter().find_map(|(k, v)| match (k.as_str(), v) {
        ("utilization", JsonVal::Num(n)) => Some(*n),
        _ => None,
    });
    let resets_at = fields.iter().find_map(|(k, v)| match (k.as_str(), v) {
        ("resets_at", JsonVal::Num(n)) if *n > 0.0 => Some(*n as u64),
        _ => None,
    });
    if resets_at.is_some_and(|t| t <= now_s) {
        return;
    }
    let (Some(win), Some(u)) = (window, util) else {
        return;
    };
    let label = plan_window_short(win);
    if windows.iter().any(|w| w.window == label) {
        return;
    }
    let pct = (u * 100.0).round().clamp(0.0, 100.0) as u8;
    windows.push(UsageWindowBar { window: label, percent: pct });
    if let Some(t) = resets_at {
        resets.push(t);
    }
}

enum JsonVal {
    Obj(Vec<(String, JsonVal)>),
    Arr,
    Str(String),
    Num(f64),
    Other,
}

struct JsonCursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonCursor<'a> {
    fn new(text: &'a str) -> Self {
        Self { bytes: text.as_bytes(), pos: 0 }
    }

    fn skip_ws(&mut self) {
        while let Some(&b) = self.bytes.get(self.pos) {
            if b.is_ascii_whitespace() {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn parse_value(&mut self) -> Option<JsonVal> {
        self.skip_ws();
        let b = *self.bytes.get(self.pos)?;
        match b {
            b'{' => self.parse_obj(),
            b'[' => self.parse_arr(),
            b'"' => self.parse_str().map(JsonVal::Str),
            b'-' | b'0'..=b'9' => self.parse_num().map(JsonVal::Num),
            b't' => self.consume_lit(b"true").then_some(JsonVal::Other),
            b'f' => self.consume_lit(b"false").then_some(JsonVal::Other),
            b'n' => self.consume_lit(b"null").then_some(JsonVal::Other),
            _ => None,
        }
    }

    fn consume_lit(&mut self, lit: &[u8]) -> bool {
        if self.bytes.get(self.pos..self.pos + lit.len()) == Some(lit) {
            self.pos += lit.len();
            true
        } else {
            false
        }
    }

    fn parse_obj(&mut self) -> Option<JsonVal> {
        self.pos += 1;
        let mut fields = Vec::new();
        loop {
            self.skip_ws();
            if self.bytes.get(self.pos) == Some(&b'}') {
                self.pos += 1;
                return Some(JsonVal::Obj(fields));
            }
            let key = self.parse_str()?;
            self.skip_ws();
            if self.bytes.get(self.pos) != Some(&b':') {
                return None;
            }
            self.pos += 1;
            let val = self.parse_value()?;
            fields.push((key, val));
            self.skip_ws();
            match self.bytes.get(self.pos) {
                Some(&b',') => self.pos += 1,
                Some(&b'}') => {
                    self.pos += 1;
                    return Some(JsonVal::Obj(fields));
                }
                _ => return None,
            }
        }
    }

    fn parse_arr(&mut self) -> Option<JsonVal> {
        self.pos += 1;
        loop {
            self.skip_ws();
            if self.bytes.get(self.pos) == Some(&b']') {
                self.pos += 1;
                return Some(JsonVal::Arr);
            }
            let _ = self.parse_value()?;
            self.skip_ws();
            match self.bytes.get(self.pos) {
                Some(&b',') => self.pos += 1,
                Some(&b']') => {
                    self.pos += 1;
                    return Some(JsonVal::Arr);
                }
                _ => return None,
            }
        }
    }

    fn parse_str(&mut self) -> Option<String> {
        self.skip_ws();
        if self.bytes.get(self.pos) != Some(&b'"') {
            return None;
        }
        self.pos += 1;
        let mut out = String::new();
        while let Some(&b) = self.bytes.get(self.pos) {
            self.pos += 1;
            match b {
                b'"' => return Some(out),
                b'\\' => {
                    let esc = *self.bytes.get(self.pos)?;
                    self.pos += 1;
                    match esc {
                        b'"' | b'\\' | b'/' => out.push(char::from(esc)),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            if self.pos + 4 <= self.bytes.len() {
                                self.pos += 4;
                            }
                        }
                        _ => out.push(char::from(esc)),
                    }
                }
                _ => out.push(char::from(b)),
            }
        }
        None
    }

    fn parse_num(&mut self) -> Option<f64> {
        let start = self.pos;
        while let Some(&b) = self.bytes.get(self.pos) {
            if matches!(b, b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E') {
                self.pos += 1;
            } else {
                break;
            }
        }
        std::str::from_utf8(self.bytes.get(start..self.pos)?).ok()?.parse().ok()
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

    #[test]
    fn parses_plan_usage_json_and_drops_expired_windows() {
        let sample = r#"{
            "claude": {
                "window": "seven_day",
                "utilization": 1.0,
                "resets_at": 2000,
                "other": {
                    "window": "five_hour",
                    "utilization": 0.0,
                    "resets_at": 1500
                }
            },
            "codex": {
                "window": "43200m",
                "utilization": 0.13,
                "resets_at": 900,
                "other": null
            },
            "antigravity": {
                "window": "seven_day",
                "utilization": 0.769,
                "resets_at": 2500,
                "other": {
                    "window": "five_hour",
                    "utilization": 0.378,
                    "resets_at": 1600
                }
            }
        }"#;
        let parsed = parse_plan_usage_json(sample, 1000);
        let claude = parsed.get("claude").expect("claude present");
        assert_eq!(claude.windows.len(), 2);
        assert_eq!(claude.windows[0].window, "7d");
        assert_eq!(claude.windows[0].percent, 100);
        assert_eq!(claude.windows[1].window, "5h");
        assert_eq!(claude.windows[1].percent, 0);
        assert!(!parsed.contains_key("codex"));
        let agy = parsed.get("antigravity").expect("antigravity present");
        assert_eq!(agy.windows[0].percent, 77);
        assert_eq!(agy.windows[1].percent, 38);
    }
}
