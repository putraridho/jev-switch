//! Summarise controlled comparisons from audit logs: no provider calls, logs only.
//!
//! Each arm (for example the router and a pinned baseline) is one `audit.jsonl` from a run of
//! the same tasks on the same repository snapshots. Per arm: turns, accepted tasks, the accepted
//! share of the checked turns (with its interval), tokens per accepted task over every turn of
//! the arm (failed attempts and rework included, since they were spent), failures and rework.
//! A turn nobody checked is unverified and is never counted as accepted.

use std::path::Path;

use serde_json::Value;

use super::helpers::OrdMap;
use super::stats::wilson;

/// Checked turns an arm needs before its rate is more than a guess (as in jev-routing).
pub const MIN_VERIFIED: i64 = 5;
pub const FAILED: [&str; 2] = ["failed", "no_route"];

/// The turn events of one audit.jsonl; lines that are not JSON or not turns are skipped.
pub fn read_turns(path: &Path) -> std::io::Result<Vec<Value>> {
    let text = std::fs::read_to_string(path)?;
    Ok(text.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter(|r| r.is_object() && r.get("event").and_then(Value::as_str) == Some("turn")).collect())
}

/// accepted / rejected / unverified. Lines written before acceptance existed carry only the
/// check's verdict, which still decides.
pub fn acceptance_of(turn: &Value) -> &'static str {
    let q = quality(turn);
    let acceptance = q.get("acceptance").and_then(Value::as_str).unwrap_or("unverified");
    if acceptance == "unverified" {
        return match turn.get("verdict").and_then(Value::as_str) {
            Some("passed") => "accepted",
            Some("failed") => "rejected",
            _ => "unverified",
        };
    }
    if acceptance == "accepted" {
        "accepted"
    } else {
        "rejected"
    }
}

fn quality(turn: &Value) -> Value {
    turn.get("quality").filter(|q| q.is_object()).cloned().unwrap_or(Value::Null)
}

/// The numbers of one arm.
#[derive(Clone, Debug, Default)]
pub struct Summary {
    pub turns: i64,
    pub accepted: i64,
    pub rejected: i64,
    pub unverified: i64,
    pub failed: i64,
    pub rework: i64,
    pub retries: i64,
    pub tokens: i64,
    pub verified: i64,
    pub rate: Option<f64>,
    pub interval: Option<(f64, f64)>,
    pub tokens_per_accepted: Option<i64>,
    pub failure_rate: Option<f64>,
}

pub fn summarise(turns: &[Value]) -> Summary {
    let mut out = Summary::default();
    for t in turns {
        let q = quality(t);
        out.turns += 1;
        match acceptance_of(t) {
            "accepted" => out.accepted += 1,
            "rejected" => out.rejected += 1,
            _ => out.unverified += 1,
        }
        out.failed += i64::from(t.get("outcome").and_then(Value::as_str).is_some_and(|o| FAILED.contains(&o)));
        out.rework += i64::from(q.get("rework").is_some_and(|r| r.as_str() != Some("none")));
        out.retries += q.get("retries").and_then(Value::as_i64).unwrap_or(0);
        out.tokens += q.get("spent_tokens").and_then(Value::as_i64).unwrap_or(0);
    }
    out.verified = out.accepted + out.rejected;
    out.rate = (out.verified != 0).then(|| out.accepted as f64 / out.verified as f64);
    out.interval = (out.verified != 0).then(|| wilson(out.accepted, out.verified));
    out.tokens_per_accepted = (out.accepted != 0 && out.tokens != 0).then(|| out.tokens.div_euclid(out.accepted));
    out.failure_rate = (out.turns != 0).then(|| out.failed as f64 / out.turns as f64);
    out
}

fn pct(x: Option<f64>) -> String {
    x.map_or("-".to_string(), |x| format!("{:.0}%", x * 100.0))
}

/// A markdown table of the arms, one column per arm.
pub fn format_arms(arms: &OrdMap<String, Summary>) -> String {
    let labels: Vec<&String> = arms.iter().map(|(l, _)| l).collect();
    type Row = (&'static str, fn(&Summary) -> String);
    let rows: [Row; 9] = [
        ("turns", |s| s.turns.to_string()),
        ("accepted tasks", |s| s.accepted.to_string()),
        ("checked turns (n)", |s| s.verified.to_string()),
        ("accepted rate", |s| match (s.rate, s.interval) {
            (Some(rate), Some((lo, hi))) => {
                format!("{} [{}-{}]{}", pct(Some(rate)), pct(Some(lo)), pct(Some(hi)), if s.verified >= MIN_VERIFIED { "" } else { " (too few)" })
            }
            _ => "-".to_string(),
        }),
        ("tokens per accepted task", |s| s.tokens_per_accepted.map_or("-".to_string(), |t| t.to_string())),
        ("failure rate", |s| pct(s.failure_rate)),
        ("rework turns", |s| s.rework.to_string()),
        ("retries (failovers)", |s| s.retries.to_string()),
        ("unverified turns", |s| s.unverified.to_string()),
    ];
    let mut lines = vec![format!("| | {} |", labels.iter().map(|l| l.as_str()).collect::<Vec<_>>().join(" | ")), format!("|---|{}", "---|".repeat(labels.len()))];
    for (name, fmt) in rows {
        let cells: Vec<String> = arms.values().map(fmt).collect();
        lines.push(format!("| {name} | {} |", cells.join(" | ")));
    }
    lines.join("\n")
}

/// One honest sentence per pair of arms with enough checked turns, else why not.
pub fn compare(arms: &OrdMap<String, Summary>) -> String {
    let labels: Vec<&String> = arms.iter().map(|(l, _)| l).collect();
    if labels.len() < 2 {
        return String::new();
    }
    let base = labels[0];
    let mut notes = Vec::new();
    for other in &labels[1..] {
        let (a, b) = (arms.get(base).expect("label"), arms.get(other).expect("label"));
        if a.verified.min(b.verified) < MIN_VERIFIED {
            notes.push(format!("{other} vs {base}: too few checked turns to compare (need {MIN_VERIFIED} per arm; run with /verify on)."));
            continue;
        }
        let ((alo, ahi), (blo, bhi)) = (a.interval.unwrap_or((0.0, 0.0)), b.interval.unwrap_or((0.0, 0.0)));
        let verdict = if blo > ahi {
            format!("{other} accepts more of its work than {base}")
        } else if bhi < alo {
            format!("{base} accepts more of its work than {other}")
        } else {
            "the accepted rates are not distinguishable".to_string()
        };
        notes.push(format!("{other} vs {base}: {verdict}."));
    }
    notes.join("\n")
}

/// `arm_paths` is a list of (label, path); returns the report text.
pub fn build_report(arm_paths: &[(String, String)]) -> std::io::Result<String> {
    let mut arms = OrdMap::new();
    for (label, path) in arm_paths {
        arms.insert(label.clone(), summarise(&read_turns(Path::new(path))?));
    }
    let text = format_arms(&arms);
    let verdict = compare(&arms);
    Ok(text + &if verdict.is_empty() { String::new() } else { format!("\n\n{verdict}") } + "\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider_eval::testutil::{write_jsonl, TempDir};
    use serde_json::json;

    fn turn(acceptance: &str, tokens: i64, outcome: &str, rework: &str, retries: i64, verdict: Option<&str>) -> Value {
        let mut row = json!({"ts_ms": 1, "project": "/p", "event": "turn", "model": "claude · m", "outcome": outcome, "elapsed_ms": 5, "prompt": "x"});
        if acceptance != "unverified" || tokens != 0 || rework != "none" || retries != 0 {
            row["quality"] = json!({"acceptance": acceptance, "spent_tokens": tokens, "rework": rework, "retries": retries});
        }
        if let Some(v) = verdict {
            row["verdict"] = json!(v);
        }
        row
    }

    fn plain(acceptance: &str, tokens: i64) -> Value {
        turn(acceptance, tokens, "answered", "none", 0, None)
    }

    fn arms(pairs: Vec<(&str, Summary)>) -> OrdMap<String, Summary> {
        let mut out = OrdMap::new();
        for (label, s) in pairs {
            out.insert(label.to_string(), s);
        }
        out
    }

    #[test]
    fn an_answer_is_never_an_accepted_task() {
        let s = summarise(&[plain("unverified", 0), plain("unverified", 500), turn("unverified", 0, "failed", "none", 0, None)]);
        assert_eq!((s.accepted, s.verified, s.unverified, s.rate), (0, 0, 3, None));
        assert_eq!(s.failure_rate, Some(1.0 / 3.0));
    }

    #[test]
    fn counts_cost_per_accepted_task_over_every_turn() {
        let s = summarise(&[plain("accepted", 1000), plain("rejected_check_failed", 3000), turn("accepted", 2000, "answered", "after_failed_check", 1, None)]);
        assert_eq!((s.accepted, s.rejected, s.rework, s.retries), (2, 1, 1, 1));
        assert_eq!(s.tokens_per_accepted, Some(3000));
        assert_eq!(s.rate, Some(2.0 / 3.0));
    }

    #[test]
    fn old_lines_with_only_a_verdict_still_count() {
        let s = summarise(&[turn("unverified", 0, "answered", "none", 0, Some("passed")), turn("unverified", 0, "answered", "none", 0, Some("failed")), plain("unverified", 0)]);
        assert_eq!((s.accepted, s.rejected, s.unverified), (1, 1, 1));
    }

    #[test]
    fn a_reverted_turn_is_not_accepted() {
        assert_eq!(acceptance_of(&plain("rejected_reverted", 0)), "rejected");
    }

    #[test]
    fn small_samples_are_marked_and_not_compared() {
        let a = summarise(&vec![plain("accepted", 0); 2]);
        let b = summarise(&vec![plain("rejected_check_failed", 0); 2]);
        assert!(format_arms(&arms(vec![("router", a.clone()), ("pinned", b.clone())])).contains("(too few)"));
        assert!(compare(&arms(vec![("pinned", b), ("router", a)])).contains("too few checked turns"));
    }

    #[test]
    fn enough_samples_can_separate_arms() {
        let good = summarise(&vec![plain("accepted", 0); 30]);
        let bad = summarise(&vec![plain("rejected_check_failed", 0); 30]);
        assert!(compare(&arms(vec![("pinned", bad), ("router", good)])).contains("router accepts more"));
        let mut mixed = vec![plain("accepted", 0); 6];
        mixed.extend(vec![plain("rejected_check_failed", 0); 4]);
        let same = summarise(&mixed);
        assert!(compare(&arms(vec![("pinned", same.clone()), ("router", same)])).contains("not distinguishable"));
    }

    #[test]
    fn reads_logs_and_skips_junk_and_other_events() {
        let tmp = TempDir::new();
        let log = tmp.path().join("a.jsonl");
        write_jsonl(&log, &[plain("accepted", 10)]);
        let mut text = std::fs::read_to_string(&log).unwrap();
        text.push_str("not json\n{\"event\": \"export\", \"path\": \"x\"}\n");
        std::fs::write(&log, text).unwrap();
        assert_eq!(read_turns(&log).unwrap().len(), 1);
    }

    #[test]
    fn the_cli_prints_one_column_per_arm_and_needs_real_files() {
        let tmp = TempDir::new();
        let (one, two) = (tmp.path().join("one.jsonl"), tmp.path().join("two.jsonl"));
        write_jsonl(&one, &vec![plain("accepted", 100); 3]);
        write_jsonl(&two, &[turn("unverified", 0, "failed", "none", 0, None)]);
        let text = build_report(&[("pinned".to_string(), one.display().to_string()), ("router".to_string(), two.display().to_string())]).unwrap();
        assert!(text.contains("| pinned | router |"));
        assert!(text.contains("accepted tasks | 3 | 0"));
        let run = |args: &[String]| crate::provider_eval::cli::main(args).unwrap();
        let arg = |s: String| vec!["audit".to_string(), "--arm".to_string(), s];
        assert_eq!(run(&arg(format!("x={}", tmp.path().join("missing.jsonl").display()))), 1);
        assert_eq!(run(&arg("nolabel".to_string())), 2);
        assert_eq!(run(&arg(format!("pinned={}", one.display()))), 0);
    }
}
