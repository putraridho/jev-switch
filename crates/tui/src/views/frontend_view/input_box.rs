//! The input line (a `›` prompt on an underline) and the status line under it.

use std::time::Instant;

use super::layout::spread;
use super::theme::Theme;
use super::INPUT_ROWS;
use crate::app::screen_state::App;
use crate::render::look;
use crate::render::{display_width, truncate_to_width};

/// Columns before the text: the prompt and a space.
const PROMPT_W: usize = 2;

/// The text starts with `!` (and not `!!`): a shell command, shown after an amber `$`.
fn shell(app: &App) -> bool {
    app.shell_line()
}

/// The input rows and where the cursor is in them: `› text` (more rows for longer text,
/// scrolling within [`INPUT_ROWS`]) and the underline in the empty colour.
pub(super) fn input_box(app: &App, w: usize, th: &Theme) -> (Vec<String>, (usize, usize)) {
    let lk = th.look();
    let text_w = w.saturating_sub(PROMPT_W).max(1);
    let ghost = app.ghost();
    if app.editor.is_empty() {
        // A suggested next prompt takes the placeholder's place, with how to take it.
        let placeholder = match &ghost {
            Some(suggestion) => suggestion.clone(),
            None if app.working.is_some() => "type to queue a message for after this turn".to_string(),
            None => "ask anything · / commands · @ files · ! shell".to_string(),
        };
        let [top, under] = look::input_line("›", "", &placeholder, w, false, &lk);
        // How to take it sits right after it, as the design has it.
        let top = if ghost.is_some() { truncate_to_width(&format!("{top}    {}", lk.faint("→ to accept")), w) } else { top };
        return (vec![top, under], (0, PROMPT_W));
    }
    let shell = shell(app);
    let (lines, (cr, cc)) = app.editor.layout(text_w);
    let first = cr.saturating_sub(INPUT_ROWS - 1);
    let mut rows = Vec::new();
    let mut cursor_col = PROMPT_W + cc;
    for (i, line) in lines.iter().enumerate().skip(first).take(INPUT_ROWS) {
        // A shell command shows after `$`, its `!` left off.
        let line = if shell && i == 0 { line.strip_prefix('!').unwrap_or(line) } else { line.as_str() };
        if shell && i == 0 && i == cr {
            cursor_col = PROMPT_W + cc.saturating_sub(1);
        }
        let lead = match (i, shell) {
            (0, true) => lk.decide("$"),
            (0, false) => lk.ink("›"),
            _ => " ".to_string(),
        };
        // The ghost text follows the cursor, on its row, cut to what is left of it.
        let rest = match &ghost {
            Some(g) if i == cr => truncate_to_width(g, text_w.saturating_sub(display_width(line))),
            _ => String::new(),
        };
        rows.push(truncate_to_width(&format!("{lead} {line}{}", lk.faint(&rest)), w));
    }
    rows.push(th.field(&look::rule(w)));
    (rows, (cr - first, cursor_col))
}

/// The status line: the mode word (`EDIT`, `SHELL`), what's happening in faint, and keycaps
/// for what the keys do right now on the right. A notice takes the place of the rest for a moment.
pub(super) fn footer(app: &App, w: usize, now: Instant, th: &Theme) -> String {
    let lk = th.look();
    let shell = shell(app);
    let word = if shell { look::mode_word("shell", &lk) } else { th.mode(app.mode) };
    // A new mode erases the old word and types itself in.
    let word = match app.moved("mode", now) {
        Some(since) => {
            let last = app.mode_word();
            word.replace(&last, &app.motion.swap(app.moments.before("mode"), &last, since))
        }
        None => word,
    };
    if let Some((text, _)) = app.notice.as_ref().filter(|(_, at)| now.duration_since(*at) < crate::app::screen_state::NOTICE_FOR) {
        // A copy notice sits flush right, where the keys were; any other notice follows the mode.
        if let Some(copied) = crate::views::screen_selection::paint_copy_notice(text, &lk) {
            return spread(&word, &copied, w);
        }
        return truncate_to_width(&format!("{word}   {}", th.warning(text)), w);
    }
    let keys: &[(&str, &str)] = if app.menu.is_some() {
        // The menu draws its own keys above the input.
        &[]
    } else if shell {
        &[("Enter", "run"), ("⌫", "on empty: back to chat")]
    } else if app.working.is_some() {
        // The working row above already says `esc to stop`.
        &[("Enter", "queue"), ("Shift+Tab", "mode")]
    } else {
        &[("Shift+Tab", "mode"), ("Ctrl+P", "commands"), ("?", "keys")]
    };
    let left = format!("{word}   {}", lk.faint(&doing(app, w, shell)));
    let left_w = display_width(&left);
    // The keys get what the mode word and a little of what's happening leave them.
    let right = th.keys(keys, w.saturating_sub(left_w.min(display_width(&word) + 16) + 3));
    spread(&left, &right, w)
}

/// What's happening, for the status line: `NORMAL · auto · thinking · 12 lines`.
fn doing(app: &App, w: usize, shell: bool) -> String {
    if shell {
        return format!("runs in {} · output goes with your next message", app.place);
    }
    let mut parts = Vec::new();
    if let Some(label) = app.vim.as_ref().and_then(|v| v.label()) {
        parts.push(label.to_string());
    }
    parts.push(app.route.clone());
    if let Some(work) = &app.working {
        parts.push(work.label.clone());
    }
    let lines = app.editor.layout(w.saturating_sub(PROMPT_W).max(1)).0.len();
    if lines > INPUT_ROWS {
        parts.push(format!("{lines} lines"));
    }
    parts.join(" · ")
}
