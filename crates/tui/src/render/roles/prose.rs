//! What the model says: narration, reasoning and the answer.
//!
//! Every block sits in the speaker column ([`look::gutter`]): the answer under the model's
//! short name (`opus`, `codex`), narration and reasoning under an empty gutter, faint, so the
//! answer is what reads first.

use super::tool::plural;
use crate::render::width::clean;
use crate::render::look::{self, Look, GUTTER};
use crate::render::style::Style;
use crate::render::text::one_line;
use crate::render::width::{clamp_width, display_width};
use crate::render::wrap::wrap_to_width;

/// The name a model speaks under in the left column: the Claude family (`opus`, `sonnet`,
/// `haiku`) when the model says it, else the provider (`codex`, `grok`; `agy` for
/// antigravity), cut to fit the column.
pub fn speaker_name(provider: &str, model: &str) -> String {
    let model = model.to_ascii_lowercase();
    if let Some(family) = ["opus", "sonnet", "haiku"].into_iter().find(|f| model.contains(f)) {
        return family.to_string();
    }
    let name = match provider.trim() {
        "antigravity" | "gemini" => "agy",
        p => p,
    };
    name.chars().take(GUTTER - 1).collect()
}

/// The speaker for a working label (`codex · gpt-6.1-sol`, as the route sets it); empty while
/// no route is known yet (`thinking`).
pub fn speaker_from_label(label: &str) -> String {
    match label.split_once(" · ") {
        Some((provider, model)) => speaker_name(provider, model),
        None if label == "thinking" || label.trim().is_empty() => String::new(),
        None => speaker_name(label, ""),
    }
}

/// What the model says between tool calls: faint, under an empty speaker column, so the
/// answer that follows is what stands out.
pub fn narration(text: &str, style: Style, width: usize) -> String {
    let width = clamp_width(width);
    let lk = Look::new(style);
    let mut rows = Vec::new();
    for line in clean(text).trim().lines() {
        for part in wrap_to_width(line, width.saturating_sub(GUTTER)) {
            rows.push(lk.faint(&part));
        }
    }
    look::gutter("", &rows, width, &lk).join("\n")
}

/// The most lines of the model's reasoning shown; the rest are counted.
pub const THINKING_LINES: usize = 3;

/// The word reasoning is shown under.
const THOUGHT: &str = "thought";

/// The trace reasoning leaves in the scrollback: `       thought · its latest line`, faint,
/// under an empty speaker column. The line is wrapped under its first word, never cut.
pub fn thought_row(latest: &str, style: Style, width: usize) -> String {
    let lk = Look::new(style);
    let latest = one_line(latest);
    if latest.is_empty() {
        return look::gutter("", &[lk.faint(THOUGHT)], clamp_width(width), &lk).join("\n");
    }
    let lead = display_width(THOUGHT) + 3; // "thought · "
    let parts = wrap_to_width(&latest, clamp_width(width).saturating_sub(GUTTER + lead).max(10));
    let rows: Vec<String> = parts
        .iter()
        .enumerate()
        .map(|(i, part)| {
            if i == 0 {
                format!("{}{}", lk.faint(&format!("{THOUGHT} · ")), lk.faint(&style.italic(part)))
            } else {
                format!("{}{}", " ".repeat(lead), lk.faint(&style.italic(part)))
            }
        })
        .collect();
    // Rows are already wrapped to fit; the gutter only adds the column.
    look::gutter("", &rows, usize::MAX / 2, &lk).join("\n")
}

/// The model's reasoning, when asked for in full: `thought` under an empty speaker column,
/// then its first lines faint italic under it, the rest counted.
pub fn thinking_block(text: &str, style: Style, width: usize) -> String {
    let width = clamp_width(width);
    let lk = Look::new(style);
    let mut lines: Vec<String> = Vec::new();
    for line in clean(text).trim().lines().filter(|l| !l.trim().is_empty()) {
        lines.extend(wrap_to_width(line.trim(), width.saturating_sub(GUTTER + 2)));
    }
    let total = lines.len();
    let mut rows = vec![lk.faint(THOUGHT)];
    for line in lines.into_iter().take(THINKING_LINES) {
        rows.push(format!("  {}", lk.faint(&style.italic(&line))));
    }
    if total > THINKING_LINES {
        let more = total - THINKING_LINES;
        rows.push(format!("  {}", lk.faint(&format!("… {} of thinking", plural(more, "more line", "more lines")))));
    }
    look::gutter("", &rows, usize::MAX / 2, &lk).join("\n")
}

/// The answer on the interactive screen: set apart by a blank line, with the model that wrote
/// it (`speaker`, may be empty) in the left column. `laid_out` is the answer already laid out
/// to `width - GUTTER` columns.
pub fn answer_panel(laid_out: &str, speaker: &str, style: Style, width: usize) -> String {
    let lk = Look::new(style);
    let rows: Vec<String> = laid_out.trim_end_matches('\n').split('\n').enumerate().map(|(i, l)| answer_row(i, l, speaker, width, &lk)).collect();
    format!("\n{}", rows.join("\n"))
}

/// Row `index` of [`answer_panel`]'s body (after its blank line): the laid-out `line` behind
/// the speaker column, which only the first row fills.
pub fn answer_row(index: usize, line: &str, speaker: &str, width: usize, lk: &Look) -> String {
    let mut row = look::gutter_row(if index == 0 { speaker } else { "" }, line, clamp_width(width), lk);
    row.truncate(row.trim_end().len());
    row
}

/// The answer: laid out text, set apart by a blank line above it and indented `margin`
/// columns so it lines up with the rows around it.
pub fn answer_block(laid_out: &str, margin: usize) -> String {
    let pad = " ".repeat(margin);
    let body: Vec<String> = laid_out.trim_end_matches('\n').split('\n').map(|l| if l.is_empty() { String::new() } else { format!("{pad}{l}") }).collect();
    format!("\n{}", body.join("\n"))
}
