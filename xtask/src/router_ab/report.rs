//! The report: each arm's pass rate, cost and time, and each arm against the baseline, task by task.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use super::row::Row;
use super::stats::{median, sign_test, wilson};

/// Below this many paired tasks the report names no winner.
const MIN_PAIRS: usize = 10;

fn arms(rows: &[Row]) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for r in rows {
        if !seen.contains(&r.arm) {
            seen.push(r.arm.clone());
        }
    }
    seen
}

fn mean(values: impl Iterator<Item = u64>) -> Option<f64> {
    let v: Vec<u64> = values.collect();
    (!v.is_empty()).then(|| v.iter().sum::<u64>() as f64 / v.len() as f64)
}

fn tokens(value: Option<f64>) -> String {
    value.map_or_else(|| "-".into(), |v| format!("{:.1}k", v / 1000.0))
}

fn arm_line(arm: &str, rows: &[&Row]) -> String {
    let passed = rows.iter().filter(|r| r.passed).count();
    let (lo, hi) = wilson(passed, rows.len());
    let mut secs: Vec<f64> = rows.iter().map(|r| r.elapsed_s).collect();
    let fresh_in = mean(rows.iter().filter_map(|r| Some(r.input_tokens? - r.cached_input_tokens.unwrap_or(0).min(r.input_tokens?))));
    let out = mean(rows.iter().filter_map(|r| r.output_tokens));
    let no_answer = rows.iter().filter(|r| r.status != "answered").count();
    format!(
        "| {arm} | {passed}/{} ({:.0}%) | {:.0}–{:.0}% | {:.1} | {} | {} | {no_answer} |\n",
        rows.len(),
        100.0 * passed as f64 / rows.len().max(1) as f64,
        100.0 * lo,
        100.0 * hi,
        median(&mut secs) / 60.0,
        tokens(fresh_in),
        tokens(out),
    )
}

/// Paired outcomes of `arm` against `base` on the same task and repetition.
fn pairs(rows: &[Row], base: &str, arm: &str) -> (usize, usize, usize, usize) {
    let outcome = |a: &str| -> BTreeMap<(String, u32), bool> { rows.iter().filter(|r| r.arm == a).map(|r| ((r.task.clone(), r.rep), r.passed)).collect() };
    let (b, a) = (outcome(base), outcome(arm));
    let (mut both, mut only_base, mut only_arm, mut neither) = (0, 0, 0, 0);
    for (key, base_passed) in &b {
        match (base_passed, a.get(key)) {
            (true, Some(true)) => both += 1,
            (true, Some(false)) => only_base += 1,
            (false, Some(true)) => only_arm += 1,
            (false, Some(false)) => neither += 1,
            (_, None) => {}
        }
    }
    (both, only_base, only_arm, neither)
}

fn verdict(base: &str, arm: &str, only_base: usize, only_arm: usize, paired: usize) -> String {
    let p = sign_test(only_base, only_arm);
    if paired < MIN_PAIRS {
        return format!("too few paired tasks ({paired} < {MIN_PAIRS}) to call it");
    }
    match (p < 0.05, only_arm > only_base) {
        (true, true) => format!("{arm} passes more than {base} (p = {p:.3})"),
        (true, false) => format!("{base} passes more than {arm} (p = {p:.3})"),
        (false, _) => format!("no significant difference (p = {p:.2})"),
    }
}

fn models_used(rows: &[&Row]) -> String {
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    for r in rows {
        *count.entry(r.model.clone().unwrap_or_else(|| "-".into())).or_default() += 1;
    }
    count.into_iter().map(|(m, n)| format!("{m} ×{n}")).collect::<Vec<_>>().join(", ")
}

/// The whole report as Markdown. `baseline` defaults to the first arm that is not `auto`.
pub fn render(rows: &[Row], baseline: Option<&str>) -> String {
    let arms = arms(rows);
    if arms.is_empty() {
        return "no runs recorded yet\n".into();
    }
    let base = baseline.map(String::from).or_else(|| arms.iter().find(|a| *a != "auto").cloned()).unwrap_or_else(|| arms[0].clone());
    let mut out = String::from("## Per arm\n\n| arm | passed | 95% interval | median min | fresh input/run | output/run | no answer |\n|---|---|---|---|---|---|---|\n");
    for arm in &arms {
        let mine: Vec<&Row> = rows.iter().filter(|r| &r.arm == arm).collect();
        out.push_str(&arm_line(arm, &mine));
    }
    out.push_str("\nTokens are per run and not comparable across providers' prices; fresh input leaves cached input out.\n\n## Against the baseline\n\n");
    for arm in arms.iter().filter(|a| **a != base) {
        let (both, only_base, only_arm, neither) = pairs(rows, &base, arm);
        let paired = both + only_base + only_arm + neither;
        let _ = writeln!(out, "- **{arm} vs {base}**: both pass {both}, only {base} {only_base}, only {arm} {only_arm}, neither {neither}. {}.", verdict(&base, arm, only_base, only_arm, paired));
    }
    out.push_str("\n## By task\n\n| task | kind |");
    out.push_str(&arms.iter().map(|a| format!(" {a} |")).collect::<String>());
    out.push_str(&format!("\n|---|---|{}\n", "---|".repeat(arms.len())));
    let mut tasks: Vec<(String, String)> = rows.iter().map(|r| (r.task.clone(), r.kind.clone())).collect();
    tasks.dedup();
    tasks.sort();
    tasks.dedup();
    for (task, kind) in tasks {
        let cells: String = arms.iter().map(|a| {
            let mine: Vec<&Row> = rows.iter().filter(|r| &r.arm == a && r.task == task).collect();
            let passed = mine.iter().filter(|r| r.passed).count();
            let model = mine.first().and_then(|r| r.model.clone()).unwrap_or_else(|| "-".into());
            format!(" {passed}/{} {model} |", mine.len())
        }).collect();
        let _ = writeln!(out, "| {task} | {kind} |{cells}");
    }
    out.push_str("\n## Models each arm used\n\n");
    for arm in &arms {
        let mine: Vec<&Row> = rows.iter().filter(|r| &r.arm == arm).collect();
        let _ = writeln!(out, "- {arm}: {}", models_used(&mine));
    }
    out
}
