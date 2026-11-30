//! The conversation pane of the full-screen layout.

mod preview;
mod welcome;

pub use preview::AnswerPreview;

use crate::app::screen_state::App;
use crate::render::roles::prose::speaker_from_label;
use crate::render::{truncate_to_width, Style};

/// The conversation rows for the chat pane, ending with the run of tool calls going on or the
/// answer as it is being written.
/// The preview is shown only while following the end; it never enters the transcript, and
/// the finished answer replaces it when the turn commits. Before the first message, the
/// welcome sits at the top of the pane when there is room for it.
pub(super) fn chat_rows(app: &App, width: usize, height: usize, style: Style) -> Vec<String> {
    let following = app.transcript.scrolled() == 0;
    let preview = app.live_answer.as_deref().filter(|t| !t.trim().is_empty()).filter(|_| following);
    // The run going on sits under the conversation while following the end.
    let run: Vec<String> = if following { app.run_rows.iter().map(|l| truncate_to_width(l, width)).collect() } else { Vec::new() };
    let Some(text) = preview else {
        if !run.is_empty() {
            let run_h = run.len().min(height);
            let mut all: Vec<String> = app.transcript.window(height - run_h).iter().map(|l| truncate_to_width(l, width)).collect();
            let skip = run.len() - run_h;
            all.extend(run.into_iter().skip(skip));
            return all;
        }
        let rows: Vec<String> = app.transcript.window(height).iter().map(|l| truncate_to_width(l, width)).collect();
        return if app.sent == 0 && app.working.is_none() { welcome::over(rows, app.transcript.len(), width, app.last_session.as_ref(), style) } else { rows };
    };
    let speaker = app.working.as_ref().map_or(String::new(), |w| speaker_from_label(&w.label));
    // A long answer keeps its newest rows, like the conversation below the fold.
    let rows = app.answer_preview.rows(text, &speaker, style, width, height);
    let above = height - rows.len();
    let mut all: Vec<String> = app.transcript.window(above).iter().map(|l| truncate_to_width(l, width)).collect();
    all.extend(rows);
    all
}
