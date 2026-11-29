//! The conversation pane of the full-screen layout.

mod welcome;

use crate::app::screen_state::App;
use crate::render::look::GUTTER;
use crate::render::roles::prose::speaker_from_label;
use crate::render::{answer_panel, answer_text, truncate_to_width, Style};

/// The conversation rows for the chat pane, ending with the answer as it is being written.
/// The preview is shown only while following the end; it never enters the transcript, and
/// the finished answer replaces it when the turn commits. Before the first message, the
/// welcome sits at the top of the pane when there is room for it.
pub(super) fn chat_rows(app: &App, width: usize, height: usize, style: Style) -> Vec<String> {
    let preview = app.live_answer.as_deref().filter(|t| !t.trim().is_empty()).filter(|_| app.transcript.scrolled() == 0);
    let Some(text) = preview else {
        let rows: Vec<String> = app.transcript.window(height).iter().map(|l| truncate_to_width(l, width)).collect();
        return if app.sent == 0 && app.working.is_none() { welcome::over(rows, app.transcript.len(), width, style) } else { rows };
    };
    let speaker = app.working.as_ref().map_or(String::new(), |w| speaker_from_label(&w.label));
    let laid = answer_panel(&answer_text(text, style, width.saturating_sub(GUTTER)), &speaker, style, width);
    let mut rows: Vec<String> = laid.split('\n').map(|l| truncate_to_width(l, width)).collect();
    // A long answer keeps its newest rows, like the conversation below the fold.
    if rows.len() > height {
        rows.drain(..rows.len() - height);
    }
    let above = height - rows.len();
    let mut all: Vec<String> = app.transcript.window(above).iter().map(|l| truncate_to_width(l, width)).collect();
    all.extend(rows);
    all
}
