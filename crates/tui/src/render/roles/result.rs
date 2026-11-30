//! What a tool returned: the row under a step, a failing call's rows and the folded output.

use std::path::Path;

use super::group::{tool_kind, ToolKind};
use super::tool::{is_delegate, plural, step_line, step_verb, tool_name, under_detail, verb_cell};
use crate::render::width::clean;
use crate::render::changes::relativize_paths;
use crate::render::look::Look;
use crate::render::style::Style;
use crate::render::text::one_line;

/// Whether a call went wrong: it failed, or it is a command whose output reports a failure.
pub fn tool_failed(tool: &str, ok: bool, text: &str) -> bool {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    !ok || (tool_kind(tool) == ToolKind::Command && reports_failure(&lines))
}

/// A worker's result, from the delegate tool's first lines: `worker w1 (gemini argon): done`
/// and `files changed (2):` become `w1 gemini · done · 2 files` (the worker as the team
/// lists it, `· took over from w2 agy` when it carries on a failed worker's part), in secondary with
/// `done` in green and any other outcome in rust. Providers are named, not coloured.
pub(super) fn worker_result(ok: bool, text: &str, lk: &Look) -> String {
    let first = text.lines().next().unwrap_or("").trim();
    let parsed = first.strip_prefix("worker ").and_then(|r| {
        let (id, rest) = r.split_once(" (")?;
        let (who, outcome) = rest.split_once("): ")?;
        Some((id, who, outcome))
    });
    let Some((id, who, outcome)) = parsed else {
        return if ok { lk.faint(&one_line(first)) } else { lk.alert(&one_line(first)) };
    };
    let files = text.lines().find_map(|l| {
        let l = l.trim();
        if l == "files changed: none" {
            return Some("no files".to_string());
        }
        let n = l.strip_prefix("files changed (")?.split(')').next()?.parse::<usize>().ok()?;
        Some(plural(n, "file", "files"))
    });
    let done = outcome.trim() == "done" && ok;
    let state = if done { lk.added("done") } else { lk.alert(outcome.trim()) };
    let provider = who.split_whitespace().next().unwrap_or(who);
    let worker = format!("{} {provider}", crate::render::text::short_worker_id(id));
    // A worker that took the part over says from whom: `took over from: w7-2 agy`.
    let from = text.lines().find_map(|l| l.trim().strip_prefix("took over from: ")).and_then(|r| r.split_once(' '));
    let attempt = from.map(|(id, p)| format!(" · took over from {} {}", crate::render::text::short_worker_id(id), p.trim())).unwrap_or_default();
    let mut s = format!("{} {state}", lk.secondary(&format!("{worker}{attempt} ·")));
    if let Some(f) = files {
        s.push_str(&lk.secondary(&format!(" · {f}")));
    }
    s
}

/// What a tool returned, in a few words, as the person wants it, under the step's detail: how
/// much was read, how many matches, the line of a command's output that says how it went, in
/// faint; a failure as `✗` and its first line in rust. `None` when the step says it all (an
/// edit shows its own diff).
pub fn tool_result_row(tool: &str, ok: bool, text: &str, style: Style, width: usize) -> Option<String> {
    tool_result_row_in(tool, ok, text, &Look::new(style), width)
}

pub(crate) fn tool_result_row_in(tool: &str, ok: bool, text: &str, lk: &Look, width: usize) -> Option<String> {
    let said = result_said(tool, ok, text, lk)?;
    let row = if said.failed { format!("{} {}", lk.alert("✗"), said.text) } else { said.text };
    Some(under_detail(&row, width))
}

/// A call that went wrong, under the run's step: `       ✗ bash   cargo test`, the mark in
/// rust and the step in secondary, the line that says what happened under its detail in rust,
/// then the output folded to its first lines in faint.
pub fn tool_failure_rows(summary: &str, ok: bool, text: &str, project: &Path, style: Style, width: usize) -> Vec<String> {
    tool_failure_rows_in(summary, ok, text, project, &Look::new(style), width)
}

pub(crate) fn tool_failure_rows_in(summary: &str, ok: bool, text: &str, project: &Path, lk: &Look, width: usize) -> Vec<String> {
    let tool = tool_name(summary);
    let body = relativize_paths(&one_line(summary), project);
    let (verb, detail) = body.split_once(' ').unwrap_or((&body, ""));
    let mut rows = vec![step_line(&lk.alert("✗"), &lk.secondary(&format!("{}{detail}", verb_cell(&step_verb(verb)))), width)];
    if let Some(said) = result_said(tool, ok, text, lk) {
        rows.push(under_detail(&said.text, width));
    }
    rows.extend(tool_output_fold_in(tool, ok, text, lk, width).into_iter().flat_map(|f| f.lines().map(str::to_string).collect::<Vec<_>>()));
    rows
}

/// What a result row says, painted, and whether it reports a failure.
pub(super) struct Said {
    pub(super) text: String,
    pub(super) failed: bool,
}

/// What a result row says. `None` when an edit's own diff says it.
pub(super) fn result_said(tool: &str, ok: bool, text: &str, lk: &Look) -> Option<Said> {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let tool_lc = tool.to_ascii_lowercase();
    let shell = matches!(tool_lc.as_str(), "bash" | "shell");
    let failed = !ok || (shell && reports_failure(&lines));
    let more = |n: usize| if n > 1 { format!("  (+{} lines)", n - 1) } else { String::new() };
    let words = if is_delegate(&tool_lc) {
        return Some(Said { text: worker_result(ok, text, lk), failed: !ok });
    } else if !ok {
        one_line(lines.first().map_or("failed", |l| l.trim()))
    } else {
        match tool_lc.as_str() {
            "edit" | "multiedit" | "write" | "notebookedit" | "todowrite" => return None,
            "read" => plural(lines.len(), "line", "lines"),
            "grep" => if lines.is_empty() { "no matches".to_string() } else { plural(lines.len(), "match", "matches") },
            "glob" | "ls" => if lines.is_empty() { "nothing found".to_string() } else { plural(lines.len(), "path", "paths") },
            _ if lines.is_empty() => "done, no output".to_string(),
            // A command says how it went at the end (`test result: ok. 12 passed`); output
            // that reports a failure is not a quiet success, whatever the exit code.
            "bash" | "shell" => format!("{}{}", one_line(lines.last().map_or("", |l| l.trim())), more(lines.len())),
            _ => format!("{}{}", one_line(lines.first().map_or("", |l| l.trim())), more(lines.len())),
        }
    };
    let text = if failed { lk.alert(&words) } else { lk.faint(&words) };
    Some(Said { text, failed })
}

/// How many lines of a failing command's output show before the fold.
pub const FOLD_KEEP: usize = 4;

/// The output of a failed tool, or a command whose output reports a failure, folded to its
/// first [`FOLD_KEEP`] lines under the step's detail, in faint, with a note counting the rest.
/// `None` for output that went well or is one line (the result row already says it).
pub fn tool_output_fold(tool: &str, ok: bool, text: &str, style: Style, width: usize) -> Option<String> {
    tool_output_fold_in(tool, ok, text, &Look::new(style), width)
}

pub(crate) fn tool_output_fold_in(tool: &str, ok: bool, text: &str, lk: &Look, width: usize) -> Option<String> {
    let lines: Vec<String> = clean(text).lines().filter(|l| !l.trim().is_empty()).map(|l| l.trim_end().to_string()).collect();
    let tool_lc = tool.to_ascii_lowercase();
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let shell = matches!(tool_lc.as_str(), "bash" | "shell");
    if lines.len() < 2 || is_delegate(&tool_lc) || !(!ok || (shell && reports_failure(&refs))) {
        return None;
    }
    // The result row above already quotes one line (a command's last, an error's first): don't
    // print it a second time under itself.
    let rest: Vec<String> = if ok { lines[..lines.len() - 1].to_vec() } else { lines[1..].to_vec() };
    let folded = crate::render::collapse::fold(&rest, FOLD_KEEP, "output cut");
    let rows: Vec<String> = folded.iter().map(|l| under_detail(&lk.faint(l), width)).collect();
    Some(rows.join("\n"))
}

/// Whether a command's output says something failed: a test run with failures, a compiler
/// error, a panic.
pub(super) fn reports_failure(lines: &[&str]) -> bool {
    lines.iter().any(|l| {
        let l = l.trim_start();
        l.contains("FAILED") || l.starts_with("error") || l.starts_with("Error") || l.contains("panicked at") || l.starts_with("FAIL ")
    })
}
