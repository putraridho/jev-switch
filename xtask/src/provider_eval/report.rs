//! Render the markdown tables and the report from graded rows.

use std::collections::BTreeMap;

use serde_json::Value;

use super::config::SMALL_N;
use super::grading::GradeRow;
use super::helpers::OrdMap;
use super::plan::Plan;
use super::pyjson::{dumps, J};
use super::stats::{baseline_sonnet, beats_baseline, call_stats, score_of, self_preference, suggest_chains, tally, wilson, CallStats, Counts, Key, SelfPref};

fn pct(x: Option<f64>) -> String {
    match x {
        None => "  -  ".to_string(),
        Some(x) => format!("{:4.0}%", 100.0 * x),
    }
}

pub fn quality_table(counts: &OrdMap<Key, Counts>) -> String {
    let mut lines = vec![
        "| task type | candidate | n | correct | partial | wrong | score | correct 95% CI | note |\n|---|---|---|---|---|---|---|---|---|".to_string(),
    ];
    let mut sorted: Vec<(&Key, &Counts)> = counts.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(b.0));
    for ((task_type, cand), c) in sorted {
        let n = c.n;
        let (lo, hi) = wilson(c.correct, n);
        let note = if n < SMALL_N { format!("n<{SMALL_N}: low confidence") } else { String::new() };
        let share = |k: i64| pct(Some(k as f64 / n as f64));
        lines.push(format!(
            "| {task_type} | {cand} | {n} | {} | {} | {} | {:.2} | {:.0}-{:.0}% | {note} |",
            share(c.correct),
            share(c.partial),
            share(c.wrong),
            score_of(c).unwrap_or(0.0),
            100.0 * lo,
            100.0 * hi
        ));
    }
    lines.join("\n")
}

pub fn calls_table(stats: &BTreeMap<String, CallStats>) -> String {
    let mut lines = vec!["| candidate | calls | ok | quota | other errors | wall mean s | wall median s |".to_string(), "|---|---|---|---|---|---|---|".to_string()];
    let fmt = |x: Option<f64>| x.map_or("-".to_string(), |x| format!("{x:.1}"));
    for (cand, s) in stats {
        lines.push(format!("| {cand} | {} | {} | {} | {} | {} | {} |", s.calls, s.ok, s.quota, s.errors, fmt(s.wall_mean), fmt(s.wall_median)));
    }
    lines.join("\n")
}

pub fn beats_section(rows: &[GradeRow]) -> String {
    let wins = beats_baseline(rows, &baseline_sonnet());
    if wins.is_empty() {
        return "No provider scored above Claude Sonnet on shared prompts.".to_string();
    }
    wins.iter()
        .map(|((task_type, cand), v)| {
            let caveat = if (v.n as i64) < SMALL_N { format!(" (only {} shared prompts: low confidence)", v.n) } else { String::new() };
            format!("- {task_type}: {cand} beats Sonnet by {:+.2} score over {} prompts{caveat}", v.delta, v.n)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn self_pref_section(flags: &[SelfPref]) -> String {
    if flags.is_empty() {
        return "Not enough cross-graded answers (need a second grader with >= 5 shared answers) to test.".to_string();
    }
    flags
        .iter()
        .map(|f| {
            let mark = if f.flagged { "  **FLAGGED: possible self-preference**" } else { "" };
            format!("- {}: scores its own provider {:+.2} vs the other grader over {} answers{mark}", f.grader, f.delta, f.n)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The wanted grader, else the one with the most rows (the first seen wins a tie).
pub fn primary_grader(rows: &[GradeRow], wanted: Option<&str>) -> Option<String> {
    if let Some(w) = wanted.filter(|w| !w.is_empty()) {
        return Some(w.to_string());
    }
    let mut graders: OrdMap<String, usize> = OrdMap::new();
    for r in rows {
        *graders.entry(r.grader.clone(), || 0) += 1;
    }
    let mut best: Option<(&String, usize)> = None;
    for (g, n) in graders.iter() {
        if best.is_none_or(|(_, m)| *n > m) {
            best = Some((g, *n));
        }
    }
    best.map(|(g, _)| g.clone())
}

pub fn build_report(plan: &Plan, answer_rows: &[Value], grade_rows: &[GradeRow], grader: Option<&str>) -> String {
    let grader = primary_grader(grade_rows, grader);
    let main: Vec<GradeRow> = grade_rows.iter().filter(|r| Some(&r.grader) == grader.as_ref()).cloned().collect();
    let counts = tally(&main);
    let chains = suggest_chains(&counts);
    let chain_json = J::Obj(chains.iter().map(|(t, v)| (t.clone(), J::strs(v))).collect());
    let parts = [
        format!(
            "# Provider eval report\n\nGrader: {}. Sample: {} prompts ({} known Sonnet misses, rest sampled). Score = correct 1, partial 0.5, wrong 0. The sample is enriched with Sonnet misses, so Sonnet's absolute numbers here are lower than its real-world rate.",
            grader.as_deref().unwrap_or("None"),
            plan.items.len(),
            plan.items.iter().filter(|i| i.miss).count()
        ),
        format!("## Quality per task type\n\n{}", if counts.is_empty() { "No grades yet.".to_string() } else { quality_table(&counts) }),
        format!("## Where each provider beats Claude Sonnet (paired, same prompts)\n\n{}", beats_section(&main)),
        format!("## Calls and latency\n\n{}", calls_table(&call_stats(answer_rows))),
        format!("## Grader self-preference\n\n{}", self_pref_section(&self_preference(grade_rows))),
        format!(
            "## Quality-only chain suggestion (not a decision: add cost, pick the knee)\n\nTypes with n >= 10 per candidate, best score first; apply with `JEV_CHAINS`.\n\n```json\n{}\n```",
            dumps(&chain_json, Some(2))
        ),
    ];
    parts.join("\n\n") + "\n"
}
