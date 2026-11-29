//! One tool call as a row, and the names a tool goes by.

use std::path::Path;

use crate::render::changes::relativize_paths;
use crate::render::look::{Look, GUTTER};
use crate::render::style::Style;
use crate::render::text::one_line;
use crate::render::width::{clamp_width, display_width, truncate_to_width};

/// A tool's name as a person reads it: an MCP tool `mcp__jev__delegate` is the worker
/// delegation, `Delegate`; another server's `mcp__srv__tool` is `srv·tool`.
pub fn display_tool(name: &str) -> String {
    let unadorned = name.strip_prefix("mcp__").unwrap_or(name);
    let (server, tool) = unadorned.split_once("__").unwrap_or(("", unadorned));
    if server == "jev" || tool == "delegate" {
        let mut c = tool.chars();
        return c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default().replace('_', " ");
    }
    match name.to_ascii_lowercase().as_str() {
        "agent" | "task" | "spawn_agent" | "invoke_subagent" | "subagent" => "Delegate".to_string(),
        _ => if server.is_empty() { tool.to_string() } else { format!("{server}·{tool}") }
    }
}

pub(super) fn is_delegate(tool: &str) -> bool {
    let t = tool.to_ascii_lowercase();
    t == "delegate"
        || t.ends_with("__delegate")
        || matches!(t.as_str(), "agent" | "task" | "spawn_agent" | "invoke_subagent" | "subagent")
}

/// The verb column of a step row: `read   `, `bash   `, `grep   ` (a longer verb gets one space).
pub(crate) const VERB_COLUMN: usize = 7;

/// Where a step's detail starts: the empty speaker gutter, the mark and its space, the verb
/// column. What a step said back (`212 lines`, an error) sits under it at this column.
pub(crate) const DETAIL_COLUMN: usize = GUTTER + 2 + VERB_COLUMN;

/// The look for a [`Style`]: the palette for the terminal's background and colour depth.
pub(crate) fn look(style: Style) -> Look {
    Look::new(style)
}

/// `verb` padded to the verb column, with at least one space after it.
pub(crate) fn verb_cell(verb: &str) -> String {
    let pad = VERB_COLUMN.saturating_sub(display_width(verb)).max(1);
    format!("{verb}{}", " ".repeat(pad))
}

/// A step under the empty speaker gutter: `       → read   src/importer.rs`. `mark` and
/// `rest` are already painted.
pub(crate) fn step_line(mark: &str, rest: &str, width: usize) -> String {
    truncate_to_width(format!("{}{mark} {rest}", " ".repeat(GUTTER)).trim_end(), clamp_width(width))
}

/// A row under a step's detail, at [`DETAIL_COLUMN`]; `text` is already painted.
pub(crate) fn under_detail(text: &str, width: usize) -> String {
    truncate_to_width(&format!("{}{text}", " ".repeat(DETAIL_COLUMN)), clamp_width(width))
}

/// A tool's verb as a step names it: lower case (`Read` → `read`, `github·create_issue`).
pub(crate) fn step_verb(tool: &str) -> String {
    display_tool(tool).to_lowercase()
}

/// One tool call as a step: `       → read   src/importer.rs`, in secondary under an empty
/// gutter, paths inside the project relative. A piece handed to a worker is
/// `       ⇉ write the parser tests` in ink: orchestration has its own mark.
pub fn tool_row(summary: &str, project: &Path, style: Style, width: usize) -> String {
    tool_row_in(summary, project, &look(style), width)
}

pub(crate) fn tool_row_in(summary: &str, project: &Path, lk: &Look, width: usize) -> String {
    let body = relativize_paths(&one_line(summary), project);
    let (verb, detail) = body.split_once(' ').unwrap_or((&body, ""));
    if is_delegate(verb) {
        let brief = if detail.is_empty() { "delegate" } else { detail };
        return step_line(&lk.ink("⇉"), &lk.ink(brief), width);
    }
    step_line(&lk.secondary("→"), &lk.secondary(&format!("{}{detail}", verb_cell(&step_verb(verb)))), width)
}

/// The tool's name: the first word of its summary (`Bash cargo test` → `Bash`).
pub fn tool_name(summary: &str) -> &str {
    summary.split_whitespace().next().unwrap_or_default()
}

pub(super) fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}
