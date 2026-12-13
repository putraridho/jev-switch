//! One finished run, as `runs.jsonl` keeps it.

use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::Path;

use super::check::Verdict;
use super::task::Task;
use super::turn::Turn;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Row {
    pub arm: String,
    pub task: String,
    pub kind: String,
    pub rep: u32,
    pub status: String,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub attempts: u32,
    pub elapsed_s: f64,
    pub input_tokens: Option<u64>,
    pub cached_input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub changed: bool,
    pub passed: bool,
    pub why: String,
}

impl Row {
    pub fn new(arm: &str, task: &Task, rep: u32, turn: &Turn, verdict: Verdict, changed: bool) -> Self {
        let r = &turn.report;
        let usage = r.usage.clone().unwrap_or_default();
        let ms = if r.elapsed_ms > 0 { r.elapsed_ms } else { turn.wall_ms };
        let why = if verdict.passed { String::new() } else if !changed { format!("changed nothing ({})", r.status) } else { verdict.why };
        Self {
            arm: arm.to_string(),
            task: task.id.clone(),
            kind: task.kind.clone(),
            rep,
            status: r.status.clone(),
            provider: r.provider.clone(),
            model: r.model.clone(),
            attempts: r.attempts,
            elapsed_s: ms as f64 / 1000.0,
            input_tokens: usage.input_tokens,
            cached_input_tokens: usage.cached_input_tokens,
            output_tokens: usage.output_tokens,
            changed,
            passed: verdict.passed,
            why,
        }
    }
}

pub fn load(out: &Path) -> Vec<Row> {
    let Ok(text) = std::fs::read_to_string(out.join("runs.jsonl")) else { return Vec::new() };
    text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

pub fn append(out: &Path, row: &Row) -> anyhow::Result<()> {
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(out.join("runs.jsonl"))?;
    writeln!(file, "{}", serde_json::to_string(row)?)?;
    Ok(())
}
