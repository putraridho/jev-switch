//! Aggregate grades into scores, intervals, paired comparisons and chain suggestions.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::answers::{answer_key, latest_by_key};
use super::config::{score, BASELINE_PREFIX, SELF_PREF_DELTA, SELF_PREF_MIN_N, SMALL_N, VERDICTS};
use super::grading::GradeRow;
use super::helpers::{provider_of, OrdMap};
use super::pynum::{field, fmean, median, truthy};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub n: i64,
    pub correct: i64,
    pub partial: i64,
    pub wrong: i64,
}

/// `(task type, candidate)`.
pub type Key = (String, String);

pub fn score_of(c: &Counts) -> Option<f64> {
    (c.n != 0).then(|| (c.correct as f64 + 0.5 * c.partial as f64) / c.n as f64)
}

/// 95% interval for a share; (0, 0) when n is 0.
pub fn wilson(k: i64, n: i64) -> (f64, f64) {
    if n == 0 {
        return (0.0, 0.0);
    }
    let z = 1.96f64;
    let (k, n) = (k as f64, n as f64);
    let (p, d) = (k / n, 1.0 + z * z / n);
    let centre = (p + z * z / (2.0 * n)) / d;
    let half = z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt() / d;
    ((centre - half).max(0.0), (centre + half).min(1.0))
}

/// Counts per (task type, candidate); unparsed rows are ignored.
pub fn tally(rows: &[GradeRow]) -> OrdMap<Key, Counts> {
    let mut out: OrdMap<Key, Counts> = OrdMap::new();
    for r in rows {
        if VERDICTS.contains(&r.verdict.as_str()) {
            let c = out.entry((r.task_type.clone(), r.candidate.clone()), Counts::default);
            c.n += 1;
            match r.verdict.as_str() {
                "correct" => c.correct += 1,
                "partial" => c.partial += 1,
                _ => c.wrong += 1,
            }
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct Paired {
    pub n: usize,
    pub delta: f64,
}

pub fn baseline_sonnet() -> String {
    format!("{BASELINE_PREFIX}sonnet")
}

/// Per (task type, candidate): prompts graded for both it and the baseline, and the mean score
/// difference (candidate minus baseline).
pub fn paired_vs_baseline(rows: &[GradeRow], baseline: &str) -> OrdMap<Key, Paired> {
    let mut by_prompt: OrdMap<Key, OrdMap<String, f64>> = OrdMap::new();
    for r in rows {
        if let Some(s) = score(&r.verdict) {
            by_prompt.entry((r.task_type.clone(), r.prompt_id.clone()), OrdMap::new).insert(r.candidate.clone(), s);
        }
    }
    let mut diffs: OrdMap<Key, Vec<f64>> = OrdMap::new();
    for ((task_type, _), scores) in by_prompt.iter() {
        if let Some(base) = scores.get(&baseline.to_string()) {
            for (cand, s) in scores.iter() {
                if cand != baseline && !cand.starts_with(BASELINE_PREFIX) {
                    diffs.entry((task_type.clone(), cand.clone()), Vec::new).push(s - base);
                }
            }
        }
    }
    let mut out = OrdMap::new();
    for (k, v) in diffs.iter() {
        out.insert(k.clone(), Paired { n: v.len(), delta: fmean(v) });
    }
    out
}

/// Where a provider scores above the baseline on shared prompts, best first.
pub fn beats_baseline(rows: &[GradeRow], baseline: &str) -> Vec<(Key, Paired)> {
    let mut wins: Vec<(Key, Paired)> = paired_vs_baseline(rows, baseline).iter().filter(|(_, v)| v.delta > 0.0).map(|(k, v)| (k.clone(), v.clone())).collect();
    wins.sort_by(|a, b| (-a.1.delta).partial_cmp(&(-b.1.delta)).unwrap_or(std::cmp::Ordering::Equal));
    wins
}

#[derive(Clone, Debug)]
pub struct SelfPref {
    pub grader: String,
    pub n: usize,
    pub delta: f64,
    pub flagged: bool,
}

/// Flag graders that score their own provider's answers above what the other graders give the
/// same answers. `rows` may mix graders; needs at least two graders to say anything.
pub fn self_preference(rows: &[GradeRow]) -> Vec<SelfPref> {
    self_preference_with(rows, SELF_PREF_MIN_N, SELF_PREF_DELTA)
}

pub fn self_preference_with(rows: &[GradeRow], min_n: usize, threshold: f64) -> Vec<SelfPref> {
    let mut by_answer: OrdMap<Key, OrdMap<String, f64>> = OrdMap::new();
    for r in rows {
        if let Some(s) = score(&r.verdict) {
            by_answer.entry((r.prompt_id.clone(), r.candidate.clone()), OrdMap::new).insert(r.grader.clone(), s);
        }
    }
    let graders: BTreeSet<&String> = by_answer.values().flat_map(|s| s.iter().map(|(g, _)| g)).collect();
    let mut flags = Vec::new();
    for grader in graders {
        let (mut own, mut other) = (Vec::new(), Vec::new());
        for ((_, cand), scores) in by_answer.iter() {
            let others: Vec<f64> = scores.iter().filter(|(g, _)| *g != grader).map(|(_, v)| *v).collect();
            if let Some(mine) = scores.get(grader) {
                if !others.is_empty() && provider_of(cand) == provider_of(grader) {
                    own.push(*mine);
                    other.push(fmean(&others));
                }
            }
        }
        if own.len() >= min_n {
            let delta = fmean(&own) - fmean(&other);
            flags.push(SelfPref { grader: grader.clone(), n: own.len(), delta, flagged: delta >= threshold });
        }
    }
    flags
}

#[derive(Clone, Debug)]
pub struct CallStats {
    pub calls: usize,
    pub ok: usize,
    pub quota: usize,
    pub errors: usize,
    pub wall_mean: Option<f64>,
    pub wall_median: Option<f64>,
}

/// Per candidate: calls, ok, quota, other errors, wall seconds (mean, median of ok calls).
pub fn call_stats(answer_rows: &[Value]) -> BTreeMap<String, CallStats> {
    let mut by: BTreeMap<String, Vec<&Value>> = BTreeMap::new();
    for r in latest_by_key(answer_rows, answer_key).values() {
        by.entry(field(r, "candidate")).or_default().push(r);
    }
    let mut out = BTreeMap::new();
    for (cand, rs) in by {
        let ok = |r: &&&Value| r.get("ok").is_some_and(truthy);
        let kind = |r: &&Value| r.get("error_kind").and_then(Value::as_str).map(str::to_string);
        let walls: Vec<f64> = rs.iter().filter(ok).filter_map(|r| r.get("wall_ms").and_then(Value::as_f64)).map(|w| w / 1000.0).collect();
        out.insert(
            cand,
            CallStats {
                calls: rs.len(),
                ok: rs.iter().filter(ok).count(),
                quota: rs.iter().filter(|r| kind(r).as_deref() == Some("quota")).count(),
                errors: rs.iter().filter(|r| !ok(r) && kind(r).as_deref() != Some("quota")).count(),
                wall_mean: (!walls.is_empty()).then(|| fmean(&walls)),
                wall_median: (!walls.is_empty()).then(|| median(&walls)),
            },
        );
    }
    out
}

/// Quality-only ordering per task type (providers only, types with n >= `min_n` for every listed
/// candidate). A starting point for `JEV_CHAINS`, not a decision: cost is not in it.
pub fn suggest_chains(counts: &OrdMap<Key, Counts>) -> OrdMap<String, Vec<String>> {
    suggest_chains_with(counts, SMALL_N)
}

pub fn suggest_chains_with(counts: &OrdMap<Key, Counts>, min_n: i64) -> OrdMap<String, Vec<String>> {
    let mut by_type: OrdMap<String, Vec<(f64, String)>> = OrdMap::new();
    for ((task_type, cand), c) in counts.iter() {
        if c.n >= min_n && !cand.starts_with(BASELINE_PREFIX) {
            by_type.entry(task_type.clone(), Vec::new).push((-score_of(c).unwrap_or(0.0), cand.clone()));
        }
    }
    let mut out = OrdMap::new();
    for (t, v) in by_type.iter() {
        let mut v = v.clone();
        v.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.1.cmp(&b.1)));
        out.insert(t.clone(), v.into_iter().map(|(_, c)| c).collect());
    }
    out
}
