//! Load the graded lunagraph prompts the eval samples from.

use std::collections::HashMap;
use std::path::Path;

use serde_json::Value;

use super::helpers::{read_jsonl, task_type_of};
use super::pyjson::J;
use super::pynum::field;

/// One graded prompt of the lunagraph run, with the original answers attached.
#[derive(Clone, Debug, Default)]
pub struct Item {
    pub id: String,
    pub category: String,
    pub task_type: String,
    pub prompt: String,
    pub context: String,
    pub files: Vec<String>,
    pub expected: String,
    pub sonnet_verdict: String,
    pub miss: bool,
    pub opus_verdict: Option<String>,
    pub baselines: Vec<(String, String)>,
    pub stratum: Option<String>,
}

impl Item {
    pub fn to_j(&self) -> J {
        let mut fields = vec![
            ("id", J::str(&self.id)),
            ("category", J::str(&self.category)),
            ("task_type", J::str(&self.task_type)),
            ("prompt", J::str(&self.prompt)),
            ("context", J::str(&self.context)),
            ("files", J::strs(&self.files)),
            ("expected", J::str(&self.expected)),
            ("sonnet_verdict", J::str(&self.sonnet_verdict)),
            ("miss", J::Bool(self.miss)),
            ("opus_verdict", J::opt_str(&self.opus_verdict)),
            ("baselines", J::Obj(self.baselines.iter().map(|(k, v)| (k.clone(), J::str(v))).collect())),
        ];
        if let Some(stratum) = &self.stratum {
            fields.push(("stratum", J::str(stratum)));
        }
        J::obj(fields)
    }

    /// An item as stored in `plan.json`.
    pub fn from_value(v: &Value) -> Item {
        let mut baselines: Vec<(String, String)> = v
            .get("baselines")
            .and_then(Value::as_object)
            .map(|m| m.iter().map(|(k, a)| (k.clone(), field_of(a))).collect())
            .unwrap_or_default();
        baselines.sort_by(|a, b| b.0.cmp(&a.0));
        Item {
            id: field(v, "id"),
            category: field(v, "category"),
            task_type: field(v, "task_type"),
            prompt: field(v, "prompt"),
            context: field(v, "context"),
            files: v.get("files").and_then(Value::as_array).map(|a| a.iter().map(field_of).collect()).unwrap_or_default(),
            expected: field(v, "expected"),
            sonnet_verdict: field(v, "sonnet_verdict"),
            miss: v.get("miss").is_some_and(super::pynum::truthy),
            opus_verdict: v.get("opus_verdict").and_then(Value::as_str).map(str::to_string),
            baselines,
            stratum: v.get("stratum").and_then(Value::as_str).map(str::to_string),
        }
    }
}

fn field_of(v: &Value) -> String {
    super::pynum::py_str(v)
}

fn sorted_files(dir: &Path, matches: impl Fn(&str) -> bool) -> Vec<std::path::PathBuf> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_str().is_some_and(&matches))
        .map(|e| e.path())
        .collect();
    files.sort();
    files
}

fn verdicts(grade_dir: &Path, prefix: &str) -> HashMap<String, Value> {
    let head = format!("{prefix}-");
    let mut out = HashMap::new();
    let found = sorted_files(grade_dir, |n| n.len() >= head.len() + 10 && n.starts_with(&head) && n.ends_with(".out.jsonl"));
    for file in found {
        for row in read_jsonl(&file) {
            if let Some(id) = row.get("id").and_then(Value::as_str) {
                out.insert(id.to_string(), row.clone());
            }
        }
    }
    out
}

fn is_sample_file(name: &str, model: &str) -> bool {
    let Some(rest) = name.strip_prefix("sample") else { return false };
    let mut chars = rest.chars();
    chars.next().is_some_and(|c| c.is_ascii_digit()) && chars.as_str() == format!(".{model}.jsonl")
}

fn answers(runs_dir: &Path, model: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for file in sorted_files(runs_dir, |n| is_sample_file(n, model)) {
        for row in read_jsonl(&file) {
            let answer = row.get("answer").and_then(Value::as_str).filter(|a| !a.is_empty());
            if let (Some(id), Some(answer)) = (row.get("id").and_then(Value::as_str), answer) {
                out.insert(id.to_string(), answer.to_string());
            }
        }
    }
    out
}

/// Every Sonnet-answered, Opus-graded prompt of the main lunagraph run, with the original Sonnet
/// (and, for misses, Opus) answers and verdicts attached.
pub fn load_graded_items(data_dir: &Path) -> Vec<Item> {
    let grade = data_dir.join("grade");
    let runs = data_dir.join("runs");
    let (sonnet_v, opus_v) = (verdicts(&grade, "s"), verdicts(&grade, "o"));
    let (sonnet_a, opus_a) = (answers(&runs, "sonnet"), answers(&runs, "opus"));
    let mut items = Vec::new();
    for row in read_jsonl(&runs.join("sample1.jsonl")) {
        let id = field(&row, "id");
        let Some(task_type) = task_type_of(&field(&row, "category")) else { continue };
        let (Some(verdict), Some(sonnet)) = (sonnet_v.get(&id), sonnet_a.get(&id)) else { continue };
        let verdict = field(verdict, "verdict");
        let mut baselines = vec![("sonnet".to_string(), sonnet.clone())];
        if let Some(opus) = opus_a.get(&id) {
            baselines.push(("opus".to_string(), opus.clone()));
        }
        items.push(Item {
            category: field(&row, "category"),
            task_type: task_type.to_string(),
            prompt: field(&row, "prompt"),
            context: field(&row, "context"),
            files: row.get("files").and_then(Value::as_array).map(|a| a.iter().map(field_of).collect()).unwrap_or_default(),
            expected: field(&row, "expected"),
            miss: verdict != "correct",
            sonnet_verdict: verdict,
            opus_verdict: opus_v.get(&id).and_then(|v| v.get("verdict")).and_then(Value::as_str).map(str::to_string),
            baselines,
            stratum: None,
            id,
        });
    }
    items
}
