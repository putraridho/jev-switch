//! What the screen looks like around the conversation: the header row (where you are, what the
//! router has), the working row, queued messages, the `/` menu, the input box (or an approval
//! card in its place) and the key hints under it, as rows of styled text and the cursor's
//! place. Pure: every screen is a snapshot test at any width, with and without colour.
//!
//! The look follows one rule: only the input box is boxed. Everything else is a row of text,
//! set apart by space, weight and a shaded band, so the conversation keeps the room.
//!
//! Every row is cut to `width - 1` columns, so no row ever wraps (the screen erases the live
//! area by counting rows).

mod activity;
mod approval;
mod elicitation;
mod chat;
mod header;
mod input_box;
mod layout;
mod menu;
mod side_panel;
mod theme;
mod worker_view;
#[cfg(test)]
mod tests;

use std::time::Instant;

use crate::app::screen_state::App;
use crate::render::look::Look;
use crate::render::{display_width, truncate_to_width, Style};
use approval::{approval_card, choice};
use chat::chat_rows;
use header::header_row;
use input_box::{footer, input_box};
use layout::{raised_row, spread};
use menu::menu_rows;
use theme::Theme;
pub use activity::{doing, working_line};
pub use worker_view::worker_log_text;
pub use side_panel::chat_width;
use activity::workers_rows;

/// The most rows of typed text the box shows; longer text scrolls with the cursor.
pub const INPUT_ROWS: usize = 8;
/// The most rows of a tool's input the approval card shows at once.
pub const CARD_INPUT_ROWS: usize = 12;

/// One drawn live area.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub rows: Vec<String>,
    /// Row and column of the text cursor; `None` hides it.
    pub cursor: Option<(usize, usize)>,
}

/// Where the live area is drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    /// Under the conversation in the terminal's own scrollback: the header rides on top of it.
    Inline,
    /// Full screen: the header is pinned to the top row instead.
    Full,
}

/// Draw the live area for `width` terminal columns at time `now`.
pub fn render(app: &App, width: usize, now: Instant, style: Style) -> Frame {
    live(app, width, now, style, Place::Inline)
}

fn live(app: &App, width: usize, now: Instant, style: Style, place: Place) -> Frame {
    let th = Theme(style);
    // One column short of the terminal, so a full row never wraps.
    let w = width.saturating_sub(1).max(20);
    let mut rows: Vec<String> = Vec::new();
    let mut cursor = None;
    if place == Place::Inline {
        rows.push(header_row(app, w, &th));
    }

    // The working row steps aside while a question waits: one thing to look at.
    if let Some(work) = app.working.as_ref().filter(|_| app.approval.is_none() && app.elicitation.is_none()) {
        let hint = "esc to stop";
        let elapsed = now.duration_since(work.started);
        // Who is working goes first when the row is short: what runs and how to stop it stay.
        let who = if work.label == "thinking" { String::new() } else { format!("{} · ", work.label) };
        let full = display_width(&working_line(work, elapsed, usize::MAX, style)) + 2;
        let right = if full + display_width(&who) + display_width(hint) + 2 <= w { format!("{who}{hint}") } else { hint.to_string() };
        let line = working_line(work, elapsed, w.saturating_sub(display_width(&right) + 4), style);
        rows.push(spread(&format!("  {line}"), &th.muted(&right), w));
    }
    // Full screen, the team has its own place: the side panel, or the strip above the chat.
    if place == Place::Inline {
        rows.extend(workers_rows(app, w, style));
    }
    for (i, queued) in app.queue.iter().take(3).enumerate() {
        let first = queued.lines().next().unwrap_or_default();
        let more = if queued.lines().count() > 1 { " …" } else { "" };
        rows.push(truncate_to_width(&format!("  {} {first}{more}", th.muted(&format!("#{}", i + 1))), w));
    }
    if app.queue.len() > 3 {
        rows.push(th.muted(&format!("  … and {} more queued", app.queue.len() - 3)));
    }

    if let Some(e) = &app.elicitation {
        let (card, at) = elicitation::card(e, w, &th);
        cursor = at.map(|(r, c)| (rows.len() + r, c));
        rows.extend(card);
    } else if let Some(c) = &app.confirm {
        rows.push(raised_row(&th.strong(&c.question), w, &th));
        rows.push(raised_row("", w, &th));
        for (i, label) in ["Yes", "No"].iter().enumerate() {
            rows.push(raised_row(&choice(i, label, i == c.selected, &th), w, &th));
        }
        rows.push(th.keys(&[("y", "yes"), ("n/Esc", "no"), ("↑↓", "move"), ("Enter", "choose")], w));
    } else if let Some(a) = &app.approval {
        rows.extend(approval_card(a, w, &th));
    } else {
        if let Some(m) = &app.menu {
            rows.extend(menu_rows(m, w, &th));
        }
        let (box_rows, at) = input_box(app, w, &th);
        cursor = Some((rows.len() + at.0, at.1));
        rows.extend(box_rows);
        rows.push(footer(app, w, now, &th));
    }
    Frame { rows, cursor }
}

/// The whole terminal, `cols` by `height`: the header pinned on top, the chat under it, and
/// the input box with its key hints at the bottom. From [`side_panel::MIN_COLS`] columns the
/// side panel stands to the right of the chat; under that the team and the plans fold into
/// one-line strips above the chat and above the input. Returns the frame (exactly `height`
/// rows) and how many rows the chat pane has.
pub fn render_full(app: &App, cols: usize, height: usize, now: Instant, style: Style) -> (Frame, usize) {
    let w = cols.saturating_sub(1).max(20);
    let lk = Look::new(style);
    let mut live = live(app, cols, now, style, Place::Full);
    // A terminal too short for the live area keeps its bottom rows (the box and the keys).
    if live.rows.len() > height {
        let cut = live.rows.len() - height;
        live.rows.drain(..cut);
        live.cursor = live.cursor.and_then(|(r, c)| r.checked_sub(cut).map(|r| (r, c)));
    }
    // The header takes the top row once there is a row to spare for it.
    let header = usize::from(height > live.rows.len());
    let room = height - live.rows.len() - header;
    let wide = side_panel::has_panel(cols);
    // The strips only take rows the chat can spare.
    let (team, plans) = if wide || room < STRIPS_MIN_CHAT {
        (Vec::new(), Vec::new())
    } else {
        (side_panel::team_strip(app, now, w, &lk), side_panel::plans_strip(app, w, &lk))
    };
    let chat_h = room - team.len() - plans.len();
    let cw = side_panel::chat_width(cols);
    let mut rows = Vec::with_capacity(height);
    if header == 1 {
        rows.push(header_row(app, w, &Theme(style)));
    }
    rows.extend(team);
    let chat = match &app.worker_view {
        Some(view) => worker_view::worker_rows(app, view, cw, chat_h, style),
        None => chat_rows(app, cw, chat_h, style),
    };
    if wide {
        let mut chat = chat;
        chat.resize(chat_h, String::new());
        rows.extend(side_panel::beside(chat, &side_panel::panel_rows(app, now, &lk), cw, &lk));
    } else {
        rows.extend(chat);
    }
    rows.extend(plans);
    let top = rows.len();
    rows.extend(live.rows);
    let cursor = live.cursor.map(|(r, c)| (r + top, c));
    (Frame { rows, cursor }, chat_h)
}

/// The fewest chat rows that leave room for the narrow terminal's strips.
const STRIPS_MIN_CHAT: usize = 10;
