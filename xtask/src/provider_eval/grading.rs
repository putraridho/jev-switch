//! Blind grading: shuffle and label the answers, ask the grader, de-blind the verdicts.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use regex::Regex;
use serde_json::Value;

use super::answers::{parallel_map, Appender, Log, Runner};
use super::config::{BASELINE_PREFIX, STOP_KINDS, VERDICTS};
use super::data::Item;
use super::helpers::{read_jsonl, stable_int};
use super::plan::Plan;
use super::prompts::RUBRIC;
use super::pyjson::J;
use super::pynum::{field, head, py_str, slice_to, truthy};
use super::pyrandom::Random;

pub const LABELS: &str = "ABCDEFGHIJKLMNOP";

/// One verdict on one candidate's answer to one prompt, as a line of `grades.jsonl`.
#[derive(Clone, Debug, Default)]
pub struct GradeRow {
    pub prompt_id: String,
    pub task_type: String,
    pub grader: String,
    pub seed: i64,
    pub candidate: String,
    pub label: String,
    pub verdict: String,
    pub why: String,
}

impl GradeRow {
    pub fn to_j(&self) -> J {
        J::obj(vec![
            ("prompt_id", J::str(&self.prompt_id)),
            ("task_type", J::str(&self.task_type)),
            ("grader", J::str(&self.grader)),
            ("seed", J::Int(self.seed)),
            ("candidate", J::str(&self.candidate)),
            ("label", J::str(&self.label)),
            ("verdict", J::str(&self.verdict)),
            ("why", J::str(&self.why)),
        ])
    }

    pub fn from_value(v: &Value) -> GradeRow {
        GradeRow {
            prompt_id: field(v, "prompt_id"),
            task_type: field(v, "task_type"),
            grader: field(v, "grader"),
            seed: v.get("seed").and_then(Value::as_i64).unwrap_or(0),
            candidate: field(v, "candidate"),
            label: field(v, "label"),
            verdict: field(v, "verdict"),
            why: field(v, "why"),
        }
    }
}

/// The fields every grade row of one prompt shares.
#[derive(Clone, Debug, Default)]
pub struct GradeBase {
    pub prompt_id: String,
    pub task_type: String,
    pub grader: String,
    pub seed: i64,
}

pub fn read_grades(path: &Path) -> Vec<GradeRow> {
    read_jsonl(path).iter().map(GradeRow::from_value).collect()
}

/// Shuffle candidates (reproducibly) and label them A, B, C...
pub fn blind_order<S: AsRef<str>>(candidates: &[S], seed: i64, grader: &str, prompt_id: &str) -> Vec<(char, String)> {
    let mut order: Vec<String> = candidates.iter().map(|c| c.as_ref().to_string()).collect();
    order.sort();
    Random::from_int(stable_int(&[&seed.to_string(), grader, prompt_id])).shuffle(&mut order);
    LABELS.chars().zip(order).collect()
}

/// `{label: (verdict, why)}` for the labels found; JSON lines first, then `A: correct`.
pub fn parse_grades(text: &str, labels: &HashSet<char>) -> HashMap<char, (String, String)> {
    let mut found: HashMap<char, (String, String)> = HashMap::new();
    let chunks = Regex::new(r"\{[^{}]*\}").expect("valid regex");
    for chunk in chunks.find_iter(text) {
        let Ok(obj) = serde_json::from_str::<Value>(chunk.as_str()) else { continue };
        let text_of = |key: &str| obj.get(key).map(py_str).unwrap_or_default();
        let label = text_of("label").trim().to_uppercase();
        let verdict = text_of("verdict").trim().to_lowercase();
        let mut chars = label.chars();
        if let (Some(l), None) = (chars.next(), chars.next()) {
            if labels.contains(&l) && VERDICTS.contains(&verdict.as_str()) {
                found.entry(l).or_insert((verdict, head(&obj.get("why").map(py_str).unwrap_or_default(), 300)));
            }
        }
    }
    let prose = Regex::new(r"(?i)\b([A-Z])\b[\s:.)\-*]{1,6}(correct|partial|wrong)\b").expect("valid regex");
    for cap in prose.captures_iter(text) {
        let label = cap[1].chars().next().unwrap_or(' ');
        if labels.contains(&label) {
            found.entry(label).or_insert((cap[2].to_lowercase(), String::new()));
        }
    }
    found
}

/// Grade rows keyed by the real candidate; unparsed labels become `unparsed`.
pub fn deblind(parsed: &HashMap<char, (String, String)>, order: &[(char, String)], base: &GradeBase) -> Vec<GradeRow> {
    order
        .iter()
        .map(|(label, candidate)| {
            let (verdict, why) = parsed.get(label).cloned().unwrap_or(("unparsed".to_string(), String::new()));
            GradeRow {
                prompt_id: base.prompt_id.clone(),
                task_type: base.task_type.clone(),
                grader: base.grader.clone(),
                seed: base.seed,
                candidate: candidate.clone(),
                label: label.to_string(),
                verdict,
                why,
            }
        })
        .collect()
}

pub fn grading_prompt(item: &Item, order: &[(char, String)], answers: &BTreeMap<String, String>) -> String {
    let mut parts = vec![RUBRIC.to_string(), String::new(), format!("Category: {}", item.category)];
    if !item.context.is_empty() {
        parts.push(format!("Earlier in the session: {}", item.context));
    }
    parts.push(format!("Prompt:\n{}", item.prompt));
    parts.push(format!("Files a correct answer must consult: {}", item.files.join(", ")));
    parts.push(format!("Expected (hint): {}", item.expected));
    parts.push(String::new());
    for (label, cand) in order {
        parts.push(format!("=== Answer {label} ===\n{}\n", answers[cand]));
    }
    let labels = order.iter().map(|(l, _)| l.to_string()).collect::<Vec<_>>().join(", ");
    parts.push(format!(
        "Judge each answer ({labels}) independently; do not guess who wrote them. Reply with one JSON object per line and nothing else: {{\"label\":\"A\",\"verdict\":\"correct|partial|wrong\",\"why\":\"<=40 words citing file:line\"}}"
    ));
    parts.join("\n")
}

/// `{candidate: answer text}` for one prompt: ok provider answers plus chosen baselines.
pub fn candidate_answers(item: &Item, answer_rows: &[Value], baselines: &[String]) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for r in answer_rows {
        let text = r.get("text").filter(|t| truthy(t));
        if field(r, "prompt_id") == item.id && r.get("ok").is_some_and(truthy) {
            if let Some(text) = text {
                out.insert(field(r, "candidate"), py_str(text));
            }
        }
    }
    for b in baselines {
        if let Some((_, answer)) = item.baselines.iter().find(|(k, _)| k == b) {
            out.insert(format!("{BASELINE_PREFIX}{b}"), answer.clone());
        }
    }
    out
}

pub fn pick_cross(prompt_ids: &[String], n: i64, seed: i64) -> HashSet<String> {
    let mut ids: Vec<&String> = prompt_ids.iter().collect();
    ids.sort_by_key(|p| stable_int(&[&seed.to_string(), "cross", p]));
    slice_to(&ids, n).iter().map(|s| s.to_string()).collect()
}

/// (item, answers) for prompts this grader has not graded yet.
pub fn grading_jobs<'a>(plan: &'a Plan, answer_rows: &[Value], grades: &[GradeRow], grader: &str, only: Option<&HashSet<String>>, baselines: &[String]) -> Vec<(&'a Item, BTreeMap<String, String>)> {
    let graded: HashSet<(&str, &str)> = grades.iter().filter(|r| r.verdict != "unparsed").map(|r| (r.prompt_id.as_str(), r.grader.as_str())).collect();
    let mut jobs = Vec::new();
    for it in &plan.items {
        if graded.contains(&(it.id.as_str(), grader)) || only.is_some_and(|o| !o.contains(&it.id)) {
            continue;
        }
        let answers = candidate_answers(it, answer_rows, baselines);
        if answers.len() > 1 || answers.keys().any(|c| !c.starts_with(BASELINE_PREFIX)) {
            jobs.push((it, answers));
        }
    }
    jobs
}

#[allow(clippy::too_many_arguments)]
pub fn run_grading(plan: &Plan, out_dir: &Path, ask_bin: &str, snapshot: &str, grader: &str, only: Option<&HashSet<String>>, baselines: &[String], workers: usize, runner: Runner, log: Log) -> usize {
    let out = out_dir.join("grades.jsonl");
    let jobs = grading_jobs(plan, &read_jsonl(&out_dir.join("answers.jsonl")), &read_grades(&out), grader, only, baselines);
    let sink = Appender::new(&out);
    let stop = AtomicBool::new(false);
    let done: usize = parallel_map(&jobs, workers, |(item, answers)| {
        if stop.load(Ordering::SeqCst) {
            return 0;
        }
        let candidates: Vec<&String> = answers.keys().collect();
        let order = blind_order(&candidates, plan.seed, grader, &item.id);
        let res = runner(ask_bin, grader, snapshot, &grading_prompt(item, &order, answers));
        let kind = res.get("error_kind").and_then(Value::as_str).unwrap_or_default();
        if STOP_KINDS.contains(&kind) {
            stop.store(true, Ordering::SeqCst);
            log(&format!("STOP grader {grader}: {kind}; re-run later to resume"));
            return 0;
        }
        let labels: HashSet<char> = order.iter().map(|(l, _)| *l).collect();
        let parsed = parse_grades(&res.get("text").map(py_str).filter(|_| res.get("text").is_some_and(|t| !t.is_null())).unwrap_or_default(), &labels);
        let base = GradeBase { prompt_id: item.id.clone(), task_type: item.task_type.clone(), grader: grader.to_string(), seed: plan.seed };
        for row in deblind(&parsed, &order, &base) {
            sink.add(&row.to_j());
        }
        1
    })
    .into_iter()
    .sum();
    log(&format!("grade[{grader}]: {done}/{} prompts graded", jobs.len()));
    done
}
