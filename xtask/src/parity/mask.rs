//! Masking what differs between two runs for no reason (times, process ids, paths), and comparing
//! two runs field by field.

use super::diff::{diff_lines, unified_diff};
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).unwrap())
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Ten or thirteen digit numbers standing alone: Unix times in seconds or milliseconds.
fn mask_unix_times(text: &str) -> String {
    static RUN: OnceLock<Regex> = OnceLock::new();
    re(&RUN, r"\d+").replace_all(text, |caps: &regex::Captures| {
        let run = &caps[0];
        let long_enough = matches!(run.chars().count(), 10 | 13);
        if long_enough && run.starts_with(|c: char| ('1'..='9').contains(&c)) {
            "<TIMESTAMP>".to_string()
        } else {
            run.to_string()
        }
    })
    .into_owned()
}

/// A process id after a timestamp (`<TIMESTAMP>-1234.json`) becomes `-<PID>`.
fn mask_timestamp_pids(text: &str) -> String {
    static AFTER: OnceLock<Regex> = OnceLock::new();
    let (mut out, mut copied) = (String::new(), 0);
    for found in re(&AFTER, r"<TIMESTAMP>-\d+").find_iter(text) {
        let follower = text[found.end()..].chars().next();
        let boundary = follower.is_none_or(|c| c == '.' || !is_word(c));
        if boundary {
            out.push_str(&text[copied..found.start() + "<TIMESTAMP>".len()]);
            out.push_str("-<PID>");
            copied = found.end();
        }
    }
    out.push_str(&text[copied..]);
    out
}

/// `text` with every given path replaced (longest first) and the per-run values masked.
pub(super) fn mask(text: &str, paths: &[(String, &str)]) -> String {
    static ISO: OnceLock<Regex> = OnceLock::new();
    static WALL: OnceLock<Regex> = OnceLock::new();
    static FINGERPRINT: OnceLock<Regex> = OnceLock::new();
    static DURATION: OnceLock<Regex> = OnceLock::new();
    static WORKED: OnceLock<Regex> = OnceLock::new();
    static PID: OnceLock<Regex> = OnceLock::new();
    let mut ordered: Vec<&(String, &str)> = paths.iter().collect();
    ordered.sort_by_key(|p| std::cmp::Reverse(p.0.chars().count()));
    let mut text = text.to_string();
    for (path, replacement) in ordered {
        text = text.replace(path.as_str(), replacement);
    }
    let text = re(&ISO, r"\b\d{4}-\d\d-\d\d[T ]\d\d:\d\d:\d\d(?:\.\d+)?(?:Z|[+-]\d\d:?\d\d)?").replace_all(&text, "<TIMESTAMP>").into_owned();
    let text = mask_timestamp_pids(&mask_unix_times(&text));
    let text = re(&WALL, r#""(wall_ms|elapsed_ms|duration_ms|latency_ms)":\d+"#).replace_all(&text, r#""${1}":<MS>"#).into_owned();
    let text = re(&FINGERPRINT, r#""fingerprint":\d+"#).replace_all(&text, r#""fingerprint":<FINGERPRINT>"#).into_owned();
    let text = re(&DURATION, r"(· )\d+(?:\.\d+)?(?:ms|s)\b").replace_all(&text, "${1}<DURATION>").into_owned();
    let text = re(&WORKED, r"(Worked for )\d+(?:\.\d+)?(?:ms|s)\b").replace_all(&text, "${1}<DURATION>").into_owned();
    re(&PID, r#"(?i)(\b(?:pid|process[_ -]?id)\b["\s:=]+)\d+"#).replace_all(&text, "${1}<PID>").into_owned()
}

/// One run's fields: stdout, stderr, exit code and each file the run left in its state folder.
pub(super) type Snapshot = BTreeMap<String, String>;

/// A unified diff for each field that differs between `old` and `new`.
pub(super) fn compare(label: &str, old: &Snapshot, new: &Snapshot) -> Vec<String> {
    let fields: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
    let mut differences = Vec::new();
    for field in fields {
        let (before, after) = (old.get(field), new.get(field));
        if before == after {
            continue;
        }
        let side = |text: Option<&String>| diff_lines(text.map_or("<missing>\n", |t| t.as_str()));
        let (before_lines, after_lines) = (side(before), side(after));
        let (a, b): (Vec<&str>, Vec<&str>) = (before_lines.iter().map(String::as_str).collect(), after_lines.iter().map(String::as_str).collect());
        differences.push(unified_diff(&a, &b, &format!("{label}/old/{field}"), &format!("{label}/new/{field}")));
    }
    differences
}
