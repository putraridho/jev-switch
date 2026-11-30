//! The conversation pane of the full-screen layout.

mod preview;
mod welcome;

pub use preview::AnswerPreview;

use crate::app::screen_state::App;
use crate::render::roles::prose::speaker_from_label;
use crate::render::{truncate_to_width, Style};
use std::time::Instant;

/// The conversation rows for the chat pane, ending with the answer as it is being written.
/// The preview is shown only while following the end; it never enters the transcript, and
/// the finished answer replaces it when the turn commits. Before the first message, the
/// welcome sits at the top of the pane when there is room for it.
pub(super) fn chat_rows(app: &App, width: usize, height: usize, now: Instant, style: Style) -> Vec<String> {
    let preview = app.live_answer.as_deref().filter(|t| !t.trim().is_empty()).filter(|_| app.transcript.scrolled() == 0);
    let Some(text) = preview else {
        let rows = transcript_rows(app, width, height, now, style);
        return if app.sent == 0 && app.working.is_none() { welcome::over(rows, app.transcript.len(), width, app.last_session.as_ref(), style) } else { rows };
    };
    let speaker = app.working.as_ref().map_or(String::new(), |w| speaker_from_label(&w.label));
    // A long answer keeps its newest rows, like the conversation below the fold.
    let rows = app.answer_preview.rows(text, &speaker, style, width, height);
    let above = height - rows.len();
    let mut all = transcript_rows(app, width, above, now, style);
    all.extend(rows);
    all
}

/// The newest `height` rows of the conversation (or the stretch scrolled to), cut to `width`.
/// Rows that just arrived ink in, top to bottom, while the screen moves.
fn transcript_rows(app: &App, width: usize, height: usize, now: Instant, style: Style) -> Vec<String> {
    let rows = app.transcript.window(height).into_iter().map(|l| truncate_to_width(&l, width));
    if app.motion.is_still() {
        return rows.collect();
    }
    let lk = crate::render::look::Look::new(style);
    rows.zip(app.transcript.ages(height, now)).map(|(row, age)| age.map_or_else(|| row.clone(), |since| app.motion.ink_row(&row, since, &lk))).collect()
}
