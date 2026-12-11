//! Does Jev's task_type judgment agree with the labelled lunagraph categories?
//!
//! Reads the JSONL written by `ROUTE_MODE=provider ROUTE_JSON=1 route prompts.jsonl` (one object
//! per prompt: id, category, prompt, task, task_confidence, security_p, very_hard_p, continues_p,
//! multi_part_p, model; `"failed": true` rows when Jev gave no answer) and prints:
//!
//! - overall agreement between the mapped category and the predicted task type
//! - a confusion matrix (rows = mapped category, columns = Jev's type)
//! - per-type precision and recall
//! - the task_confidence distribution (share below 0.5 and 0.7)
//! - how often the routing decision would differ from "stay on Claude Sonnet"
//! - up to 3 example misses per confusion pair
//!
//! `cargo xtask task-type-accuracy out.jsonl [--pairs N] [--examples N]`
//!
//! Caveat: the lunagraph categories were written for a Sonnet-vs-Opus study, not for this router.
//! `TASK_MAP` (single definition, in `provider_eval::config`) is a judgment call, and several
//! categories are genuinely ambiguous (refactor and test as "feature", locate and trace as
//! "explain", followup as "unclear"). Low agreement is therefore a prompt to read the example
//! misses, not proof that Jev is wrong; the examples show which side the mismatch is on.
//! Categories with no mapping (and the types frontend, docs and current_info, which no category
//! maps to) are not measured.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

use crate::provider_eval::argparse::{self, Opt, Takes};
use crate::provider_eval::config::TASK_MAP;
use crate::provider_eval::helpers::OrdMap;
use crate::provider_eval::pynum::{field, head, ljust, py_str, rjust, slice_to, truthy};

/// "No change" for a user already on Claude Sonnet.
const STAY_MODEL: &str = "claude-sonnet-5-5";
const CONF_CUTS: [f64; 2] = [0.5, 0.7];
const PROG: &str = "xtask task-type-accuracy";
const USAGE: &str = "[-h] [--examples EXAMPLES] [--pairs PAIRS] jsonl";

/// Rows of the route output; blank and broken lines are skipped (and counted by the caller as
/// missing, since the file is expected to hold one row per prompt).
pub fn load_rows(path: &Path) -> std::io::Result<Vec<Value>> {
    let text = std::fs::read_to_string(path)?;
    Ok(text.lines().map(str::trim).filter(|l| !l.is_empty()).filter_map(|l| serde_json::from_str(l).ok()).collect())
}

#[derive(Debug, Default, Clone)]
pub struct TypeStats {
    pub actual: usize,
    pub predicted: usize,
    pub precision: Option<f64>,
    pub recall: Option<f64>,
}

#[derive(Debug, Default)]
pub struct Confidence {
    pub below_half: Option<f64>,
    pub below_seven_tenths: Option<f64>,
    pub n: usize,
}

pub type Pair = (String, String);

#[derive(Debug, Default)]
pub struct Analysis {
    pub rows: usize,
    pub failed: usize,
    pub answered: usize,
    pub mapped: usize,
    pub unmapped: usize,
    pub agree: usize,
    pub agreement: Option<f64>,
    pub confusion: BTreeMap<Pair, usize>,
    pub per_type: BTreeMap<String, TypeStats>,
    pub confidence: Confidence,
    pub models: Vec<(String, usize)>,
    pub differ: usize,
    pub differ_share: Option<f64>,
    pub miss_examples: BTreeMap<Pair, Vec<Value>>,
}

fn mapped_type<'a>(task_map: &'a [(&str, &str)], category: &str) -> Option<&'a str> {
    task_map.iter().find(|(c, _)| *c == category).map(|(_, t)| *t)
}

fn confidence_of(v: &Value) -> Option<f64> {
    match v {
        Value::Null => None,
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        Value::Bool(b) => Some(f64::from(u8::from(*b))),
        _ => None,
    }
}

/// All numbers of the report from the route rows. Pure: no printing, no IO.
pub fn analyze(rows: &[Value], task_map: &[(&str, &str)], examples: usize) -> Analysis {
    let is_failed = |r: &Value| r.get("failed").is_some_and(truthy);
    let failed = rows.iter().filter(|r| is_failed(r)).count();
    let answered: Vec<&Value> = rows.iter().filter(|r| !is_failed(r) && r.get("task").is_some_and(truthy)).collect();
    let category_of = |r: &Value| r.get("category").and_then(Value::as_str).and_then(|c| mapped_type(task_map, c)).map(str::to_string);
    let mapped: Vec<(&Value, String)> = answered.iter().filter_map(|r| category_of(r).map(|t| (*r, t))).collect();

    let mut confusion: BTreeMap<Pair, usize> = BTreeMap::new();
    for (r, want) in &mapped {
        *confusion.entry((want.clone(), field(r, "task"))).or_default() += 1;
    }
    let agree: usize = confusion.iter().filter(|((w, g), _)| w == g).map(|(_, n)| n).sum();

    let mut per_type = BTreeMap::new();
    let types: std::collections::BTreeSet<&String> = confusion.keys().flat_map(|(w, g)| [w, g]).collect();
    for t in types {
        let tp = confusion.get(&(t.clone(), t.clone())).copied().unwrap_or(0);
        let actual: usize = confusion.iter().filter(|((w, _), _)| w == t).map(|(_, n)| n).sum();
        let predicted: usize = confusion.iter().filter(|((_, g), _)| g == t).map(|(_, n)| n).sum();
        per_type.insert(
            t.clone(),
            TypeStats {
                actual,
                predicted,
                precision: (predicted != 0).then(|| tp as f64 / predicted as f64),
                recall: (actual != 0).then(|| tp as f64 / actual as f64),
            },
        );
    }

    let confs: Vec<f64> = answered.iter().filter_map(|r| r.get("task_confidence").and_then(confidence_of)).collect();
    let below = |cut: f64| (!confs.is_empty()).then(|| confs.iter().filter(|x| **x < cut).count() as f64 / confs.len() as f64);
    let confidence = Confidence { below_half: below(CONF_CUTS[0]), below_seven_tenths: below(CONF_CUTS[1]), n: confs.len() };

    let mut counted: OrdMap<String, usize> = OrdMap::new();
    for r in &answered {
        *counted.entry(r.get("model").map_or("none".to_string(), py_str), || 0) += 1;
    }
    let mut models: Vec<(String, usize)> = counted.iter().map(|(m, n)| (m.clone(), *n)).collect();
    models.sort_by_key(|m| std::cmp::Reverse(m.1));
    let differ: usize = models.iter().filter(|(m, _)| m != STAY_MODEL).map(|(_, n)| n).sum();

    let mut miss_examples: BTreeMap<Pair, Vec<Value>> = BTreeMap::new();
    for (r, want) in &mapped {
        let got = field(r, "task");
        if *want != got {
            let slot = miss_examples.entry((want.clone(), got)).or_default();
            if slot.len() < examples {
                slot.push((*r).clone());
            }
        }
    }

    Analysis {
        rows: rows.len(),
        failed,
        answered: answered.len(),
        mapped: mapped.len(),
        unmapped: answered.len() - mapped.len(),
        agree,
        agreement: (!mapped.is_empty()).then(|| agree as f64 / mapped.len() as f64),
        confusion,
        per_type,
        confidence,
        models,
        differ,
        differ_share: (!answered.is_empty()).then(|| differ as f64 / answered.len() as f64),
        miss_examples,
    }
}

fn pct(x: Option<f64>) -> String {
    x.map_or("n/a".to_string(), |x| format!("{:.1}%", 100.0 * x))
}

fn matrix(confusion: &BTreeMap<Pair, usize>, types: &[&String]) -> Vec<String> {
    let w = types.iter().map(|t| t.chars().count()).chain([8]).max().unwrap_or(8);
    let cell = |want: &String, got: &String| confusion.get(&(want.clone(), got.clone())).copied().unwrap_or(0);
    let heads: Vec<String> = types.iter().map(|t| rjust(&head(t, w), w)).collect();
    let mut lines = vec![format!("  {} {} {}", ljust("mapped \\ Jev", w), heads.join(" "), rjust("total", 6))];
    for want in types {
        let counts: Vec<usize> = types.iter().map(|got| cell(want, got)).collect();
        let total: usize = counts.iter().sum();
        if total == 0 {
            continue;
        }
        let cells: Vec<String> = counts.iter().map(|c| rjust(&if *c != 0 { c.to_string() } else { ".".to_string() }, w)).collect();
        lines.push(format!("  {} {} {}", ljust(want, w), cells.join(" "), rjust(&total.to_string(), 6)));
    }
    lines
}

fn clip(text: &str, n: usize) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= n {
        text
    } else {
        format!("{}...", head(&text, n - 3))
    }
}

fn float_field(r: &Value, key: &str) -> f64 {
    r.get(key).and_then(confidence_of).unwrap_or(0.0)
}

/// The report as text. `pairs` limits how many confusion pairs show examples (most frequent
/// first); 0 shows all.
pub fn render(res: &Analysis, pairs: i64) -> String {
    let mut out = vec!["TASK TYPE ACCURACY".to_string(), "=".repeat(18)];
    out.push(format!(
        "{} prompts: {} answered, {} failed (Jev gave no answer), {} answered with a category TASK_MAP does not map (not measured)",
        res.rows, res.answered, res.failed, res.unmapped
    ));
    out.push(String::new());
    out.push("NOTE: the category -> type mapping is approximate (see TASK_MAP in provider_eval/config.py).".to_string());
    out.push("Low agreement is a prompt to read the examples below, not proof of a Jev error.".to_string());
    out.push(String::new());
    out.push(format!("Agreement (mapped category == Jev's type): {}/{} = {}", res.agree, res.mapped, pct(res.agreement)));
    out.push(String::new());

    let types: Vec<&String> = res.per_type.keys().collect();
    out.push("Confusion matrix (rows: what the category maps to, columns: what Jev said)".to_string());
    out.extend(matrix(&res.confusion, &types));
    out.push(String::new());

    out.push("Per type (precision = of Jev's calls of this type how many the mapping agrees with; recall = of the mapped ones how many Jev found)".to_string());
    out.push(format!("  {}{}{}{}{}", ljust("type", 12), rjust("mapped", 8), rjust("jev", 8), rjust("precision", 11), rjust("recall", 9)));
    for (t, s) in &res.per_type {
        out.push(format!(
            "  {}{}{}{}{}",
            ljust(t, 12),
            rjust(&s.actual.to_string(), 8),
            rjust(&s.predicted.to_string(), 8),
            rjust(&pct(s.precision), 11),
            rjust(&pct(s.recall), 9)
        ));
    }
    out.push(String::new());

    let c = &res.confidence;
    out.push(format!("task_confidence (n={}): below 0.5: {}   below 0.7: {}", c.n, pct(c.below_half), pct(c.below_seven_tenths)));
    out.push(String::new());

    out.push(format!(
        "Routing decision (Claude + Codex Plus, first turn): differs from staying on {STAY_MODEL} for {}/{} = {} of answered prompts",
        res.differ,
        res.answered,
        pct(res.differ_share)
    ));
    for (m, n) in &res.models {
        out.push(format!("  {m:<22}{n:>6}"));
    }
    out.push(String::new());

    let mut order: Vec<&Pair> = res.miss_examples.keys().collect();
    order.sort_by(|a, b| res.confusion[*b].cmp(&res.confusion[*a]).then_with(|| a.cmp(b)));
    let shown: Vec<&Pair> = if pairs == 0 { order.clone() } else { slice_to(&order, pairs).to_vec() };
    out.push(format!("Example misses ({} of {} confusion pairs, most frequent first)", shown.len(), order.len()));
    for pair in shown {
        let (want, got) = pair;
        out.push(format!("* mapped {want} -> Jev {got}  ({} prompts)", res.confusion[pair]));
        for r in &res.miss_examples[pair] {
            out.push(format!(
                "    [{}] category={} conf={:.2} sec={:.2}  {}",
                r.get("id").map_or("None".to_string(), py_str),
                r.get("category").map_or("None".to_string(), py_str),
                float_field(r, "task_confidence"),
                float_field(r, "security_p"),
                clip(&r.get("prompt").map_or(String::new(), py_str), 170)
            ));
        }
    }
    out.join("\n")
}

/// Entry point of `cargo xtask task-type-accuracy`; returns the exit code.
pub fn main(args: &[String]) -> anyhow::Result<i32> {
    let opts = [Opt::default("--examples", Takes::Int, "3"), Opt::default("--pairs", Takes::Int, "12")];
    let parsed = match argparse::parse(&["jsonl"], &opts, args) {
        Ok(p) => p,
        Err(stop) => return Ok(argparse::report(PROG, USAGE, stop)),
    };
    let path = &parsed.positionals[0];
    let rows = match load_rows(Path::new(path)) {
        Ok(rows) => rows,
        Err(e) => {
            eprintln!("cannot read {path}: {e}");
            return Ok(1);
        }
    };
    if rows.is_empty() {
        eprintln!("no rows in {path}");
        return Ok(1);
    }
    let examples = parsed.int("--examples").unwrap_or(3).max(0) as usize;
    println!("{}", render(&analyze(&rows, &TASK_MAP, examples), parsed.int("--pairs").unwrap_or(12)));
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider_eval::testutil::{write_jsonl, TempDir};
    use serde_json::json;

    fn row(i: u32, category: &str, task: &str, conf: f64, model: &str, prompt: Option<&str>) -> Value {
        json!({"id": format!("P{i}"), "category": category, "prompt": prompt.map_or(format!("prompt {i}"), str::to_string), "task": task,
               "task_confidence": conf, "security_p": 0.1, "very_hard_p": 0.1, "continues_p": 0.1, "multi_part_p": 0.1, "model": model})
    }

    fn base(i: u32, category: &str, task: &str) -> Value {
        row(i, category, task, 0.9, "claude-sonnet-5-5", None)
    }

    fn rows() -> Vec<Value> {
        vec![
            row(1, "security", "security", 0.95, "claude-fable-5-2", None),
            row(2, "security", "review", 0.60, "claude-opus-5-5", Some("audit the login flow")),
            row(3, "debug", "hard_debug", 0.80, "gpt-6.1-sol", None),
            row(4, "refactor", "feature", 0.45, "claude-sonnet-5-5", None),
            row(5, "locate", "feature", 0.65, "claude-sonnet-5-5", Some("where is X")),
            row(6, "trace", "feature", 0.75, "claude-sonnet-5-5", Some("trace Y")),
            row(7, "explain", "explain", 0.90, "gpt-6.1-terra", None),
            base(8, "mystery", "explain"),
            json!({"id": "P9", "category": "debug", "failed": true}),
        ]
    }

    fn analysis() -> Analysis {
        analyze(&rows(), &TASK_MAP, 3)
    }

    fn pair(a: &str, b: &str) -> Pair {
        (a.to_string(), b.to_string())
    }

    #[test]
    fn counts_failures_and_unmapped_separately() {
        let r = analysis();
        assert_eq!((r.rows, r.failed, r.answered, r.unmapped, r.mapped), (9, 1, 8, 1, 7));
    }

    #[test]
    fn agreement() {
        let r = analysis();
        assert_eq!(r.agree, 4);
        assert!((r.agreement.unwrap() - 4.0 / 7.0).abs() < 1e-12);
    }

    #[test]
    fn confusion_matrix() {
        let c = analysis().confusion;
        assert_eq!(c[&pair("explain", "feature")], 2);
        assert_eq!(c[&pair("security", "review")], 1);
        assert_eq!(c[&pair("feature", "feature")], 1);
        assert_eq!(c.values().sum::<usize>(), 7);
    }

    #[test]
    fn precision_and_recall() {
        let t = analysis().per_type;
        assert_eq!(t["feature"].predicted, 3);
        assert!((t["feature"].precision.unwrap() - 1.0 / 3.0).abs() < 1e-12);
        assert!((t["feature"].recall.unwrap() - 1.0).abs() < 1e-12);
        assert!((t["explain"].recall.unwrap() - 1.0 / 3.0).abs() < 1e-12);
        assert!((t["explain"].precision.unwrap() - 1.0).abs() < 1e-12);
        assert_eq!(t["review"].recall, None);
        assert_eq!(t["review"].precision, Some(0.0));
    }

    #[test]
    fn confidence_shares_cover_every_answered_prompt() {
        let c = analysis().confidence;
        assert_eq!(c.n, 8);
        assert!((c.below_half.unwrap() - 1.0 / 8.0).abs() < 1e-12);
        assert!((c.below_seven_tenths.unwrap() - 3.0 / 8.0).abs() < 1e-12);
    }

    #[test]
    fn decision_differs_from_staying_on_sonnet() {
        let r = analysis();
        assert_eq!(r.differ, 4);
        assert!((r.differ_share.unwrap() - 0.5).abs() < 1e-12);
    }

    #[test]
    fn none_model_counts_as_a_difference() {
        let res = analyze(&[row(1, "debug", "hard_debug", 0.9, "none", None)], &TASK_MAP, 3);
        assert_eq!(res.differ, 1);
    }

    #[test]
    fn at_most_n_examples_per_pair() {
        let rows: Vec<Value> = (0..5).map(|i| row(i, "locate", "feature", 0.9, "claude-sonnet-5-5", Some(&format!("q{i}")))).collect();
        let res = analyze(&rows, &TASK_MAP, 3);
        assert_eq!(res.miss_examples[&pair("explain", "feature")].len(), 3);
        assert_eq!(res.confusion[&pair("explain", "feature")], 5);
    }

    #[test]
    fn custom_map_and_empty_input() {
        let res = analyze(&[base(1, "x", "docs")], &[("x", "docs")], 3);
        assert_eq!(res.agreement, Some(1.0));
        let empty = analyze(&[], &TASK_MAP, 3);
        assert_eq!(empty.agreement, None);
        assert_eq!(empty.differ_share, None);
        render(&empty, 12);
    }

    #[test]
    fn report_has_every_section_and_the_caveat() {
        let text = render(&analysis(), 12);
        for needle in [
            "approximate", "not proof", "Agreement", "Confusion matrix", "Per type", "below 0.5: 12.5%", "below 0.7: 37.5%", "differs from staying on", "50.0%", "1 failed",
            "mapped explain -> Jev feature  (2 prompts)", "[P5]", "where is X",
        ] {
            assert!(text.contains(needle), "missing {needle}");
        }
    }

    #[test]
    fn pairs_limit() {
        let mut all = rows();
        all.push(base(20, "debug", "review"));
        let res = analyze(&all, &TASK_MAP, 3);
        assert!(render(&res, 1).contains("1 of 3 confusion pairs"));
        assert!(render(&res, 0).contains("3 of 3 confusion pairs"));
    }

    #[test]
    fn long_prompts_are_clipped() {
        let text = render(&analyze(&[row(1, "locate", "feature", 0.9, "claude-sonnet-5-5", Some(&"word ".repeat(200)))], &TASK_MAP, 3), 12);
        assert!(text.contains("..."));
        assert!(text.lines().map(|l| l.chars().count()).max().unwrap() < 260);
    }

    #[test]
    fn load_rows_skips_blank_and_broken_lines() {
        let tmp = TempDir::new();
        let path = tmp.path().join("out.jsonl");
        std::fs::write(&path, format!("{}\n\nnot json\n{}\n", rows()[0], rows()[1])).unwrap();
        let ids: Vec<String> = load_rows(&path).unwrap().iter().map(|r| r["id"].as_str().unwrap().to_string()).collect();
        assert_eq!(ids, ["P1", "P2"]);
        write_jsonl(&path, &[]);
        assert_eq!(main(&[path.display().to_string()]).unwrap(), 1);
    }
}
