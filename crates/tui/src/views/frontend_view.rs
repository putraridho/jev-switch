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
mod arrive;
mod elicitation;
mod chat;
mod header;
mod input_box;
mod layout;
mod menu;
mod overlay;
mod side_panel;
mod squeeze;
mod theme;
mod worker_view;
#[cfg(test)]
mod tests;

use std::time::Instant;

use crate::app::screen_state::App;
use crate::render::look::Look;
use crate::render::motion::Edge;
use crate::render::{truncate_to_width, Style};
use approval::{approval_card, confirm_rows};
use chat::chat_rows;
use header::header_row;
use input_box::{footer, input_box};
use menu::menu_rows;
use theme::Theme;
pub use activity::{doing, working_line};
pub use chat::AnswerPreview;
pub use worker_view::worker_log_text;
pub use side_panel::{chat_width, has_panel};
pub use overlay::page as sheet_page;
pub use overlay::sheet_room;
use activity::{working_row, workers_rows};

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

/// Draw the live area for `width` terminal columns at time `now`, as tall as it needs.
pub fn render(app: &App, width: usize, now: Instant, style: Style) -> Frame {
    live(app, width, usize::MAX, now, style, Place::Inline)
}

/// Rows of a terminal the inline live area leaves to the scrollback above it, so the whole
/// area stays on screen and the next draw can erase it by counting rows.
pub const INLINE_MARGIN: usize = 2;

/// The inline live area on a terminal `width` by `height`: never taller than the terminal
/// less [`INLINE_MARGIN`] (cards and the menu squeeze, the header goes first), so it never
/// scrolls off the top.
pub fn render_within(app: &App, width: usize, height: usize, now: Instant, style: Style) -> Frame {
    let budget = height.saturating_sub(INLINE_MARGIN).max(1);
    let mut frame = live(app, width, budget, now, style, Place::Inline);
    keep_bottom(&mut frame, budget);
    frame
}

/// The fewest rows a card or menu is given before the rows above it give way.
const CARD_FLOOR: usize = 6;

/// Cut a frame taller than `height` from the top: only the rows above the card or the box
/// are left there once the card has squeezed.
fn keep_bottom(frame: &mut Frame, height: usize) {
    if frame.rows.len() > height {
        let cut = frame.rows.len() - height;
        frame.rows.drain(..cut);
        frame.cursor = frame.cursor.and_then(|(r, c)| r.checked_sub(cut).map(|r| (r, c)));
    }
}

/// The live area for `width` columns in at most `budget` rows (as far as squeezing goes).
fn live(app: &App, width: usize, budget: usize, now: Instant, style: Style, place: Place) -> Frame {
    let th = Theme::new(style);
    // One column short of the terminal, so a full row never wraps.
    let w = width.saturating_sub(1).max(20);
    let mut rows: Vec<String> = Vec::new();
    let mut cursor = None;
    if place == Place::Inline {
        rows.push(header_row(app, w, &th));
    }

    // Inline, the run going on sits above the working row (full screen, under the chat).
    if place == Place::Inline && app.working.is_some() {
        rows.extend(app.run_rows.iter().map(|r| truncate_to_width(r, w)));
    }
    // The working row steps aside while a question waits: one thing to look at.
    if let Some(work) = app.working.as_ref().filter(|_| app.approval.is_none() && app.elicitation.is_none()) {
        rows.push(working_row(work, now.duration_since(work.started), app.worker_view.is_some(), w, style));
    }
    // Full screen, the team has its own place: the side panel, or the strip above the chat.
    if place == Place::Inline {
        rows.extend(workers_rows(app, w, now, style));
    }
    for (i, queued) in app.queue.iter().take(3).enumerate() {
        let first = queued.lines().next().unwrap_or_default();
        let more = if queued.lines().count() > 1 { " …" } else { "" };
        rows.push(truncate_to_width(&format!("  {} {first}{more}", th.muted(&format!("#{}", i + 1))), w));
    }
    if app.queue.len() > 3 {
        rows.push(th.muted(&format!("  … and {} more queued", app.queue.len() - 3)));
    }

    // The card or menu gets the rows left under what is above it, and at least a few: what
    // is above it gives way before the card does.
    let room = budget.saturating_sub(rows.len()).max(budget.min(CARD_FLOOR));
    // A card or the menu opens: its top rule draws across and its rows ink in.
    let opening = app.reveal("card", now);
    let lk = th.look();
    let open = |mut card: Vec<String>, edge| {
        opening.rows(&mut card, w, edge, &lk);
        card
    };
    if let Some(e) = &app.elicitation {
        let (card, at) = elicitation::card(e, w, room, &th);
        cursor = at.map(|(r, c)| (rows.len() + r, c));
        rows.extend(open(card, Edge::Left));
    } else if let Some(c) = &app.confirm {
        rows.extend(open(confirm_rows(&c.question, c.selected, w, room, &th), Edge::Left));
    } else if let Some(a) = &app.approval {
        rows.extend(open(approval_card(a, w, room, &th), Edge::Left));
    } else {
        let (box_rows, at) = input_box(app, w, &th);
        if let Some(m) = &app.menu {
            rows.extend(open(menu_rows(m, w, room.saturating_sub(box_rows.len() + 1), &th), Edge::Centre));
        }
        cursor = Some((rows.len() + at.0, at.1));
        rows.extend(box_rows);
        rows.push(footer(app, w, now, &th));
    }
    Frame { rows, cursor }
}

/// The whole terminal, `cols` by `height`: the header pinned on top, the chat under it, and
/// the input box with its key hints at the bottom. From [`side_panel::MIN_COLS`] columns the
/// side panel stands to the right of the chat; under that the team and the plans fold into
/// one-line strips above the chat and above the input, and as the terminal crosses that width
/// the panel folds into them (or unfolds) in four steps. Returns the frame (exactly `height`
/// rows) and how many rows the chat pane has.
pub fn render_full(app: &App, cols: usize, height: usize, now: Instant, style: Style) -> (Frame, usize) {
    let w = cols.saturating_sub(1).max(20);
    let lk = Look::new(style);
    let mut live = live(app, cols, height, now, style, Place::Full);
    // A card or menu taller than the terminal has squeezed to fit; on a terminal shorter
    // still, the bottom rows (the choices, the box and the keys) are kept.
    keep_bottom(&mut live, height);
    // The header takes the top row once there is a row to spare for it.
    let header = usize::from(height > live.rows.len());
    let room = height - live.rows.len() - header;
    let wide = side_panel::has_panel(cols);
    // The strips only take rows the chat can spare.
    let (mut team, mut plans) = if wide || room < STRIPS_MIN_CHAT {
        (Vec::new(), Vec::new())
    } else {
        (side_panel::team_strip(app, now, w, &lk), side_panel::plans_strip(app, now, w, &lk))
    };
    // As the terminal crosses the panel's width, the panel folds into the strips or unfolds.
    arrive::strips(app, &mut team, now, &lk);
    arrive::strips(app, &mut plans, now, &lk);
    let fold = arrive::panel_fold(app, side_panel::PANEL, now);
    let chat_h = room - team.len() - plans.len();
    let cw = side_panel::chat_width(cols);
    let mut rows = Vec::with_capacity(height);
    if header == 1 {
        rows.push(arrive::header(app, header_row(app, w, &Theme::new(style)), w, now));
    }
    rows.extend(team);
    let chat = match &app.worker_view {
        Some(view) => worker_view::worker_rows(app, view, cw, chat_h, style),
        None => chat_rows(app, cw, chat_h, now, style),
    };
    if wide || fold.is_some() {
        let mut chat = chat;
        chat.resize(chat_h, String::new());
        let panel = side_panel::panel_rows(app, now, chat_h, &lk);
        rows.extend(match fold {
            Some(shown) => side_panel::folding(chat, &panel, shown, w, &lk),
            None => side_panel::beside(chat, &panel, cw, &lk),
        });
    } else {
        rows.extend(chat);
    }
    rows.extend(plans);
    let top = rows.len();
    rows.extend(live.rows);
    let mut cursor = live.cursor.map(|(r, c)| (r + top, c));
    // An open sheet sits over all of it until Esc closes it.
    // Only the topmost box opens; one under it stays as it was.
    let opening = app.reveal_sheet(now);
    let open = if app.picker.is_none() && app.view.is_none() { opening } else { crate::render::motion::Reveal::OPEN };
    if let Some(sheet) = &app.sheet {
        overlay::draw(&mut rows, sheet, w, &open, &lk);
        cursor = None;
    } else if let Some(selected) = app.stop_menu {
        let running = app.workers.iter().filter(|wk| wk.running).count();
        let text = crate::views::agent_orch::stop::stop_menu_text(selected, &side_panel::planner(app), running, w, style);
        overlay::draw_keyed(&mut rows, &crate::app::screen_state::OpenSheet::new(&text), &crate::views::agent_orch::stop::KEYS, w, &open, &lk);
        cursor = None;
    }
    // A view a command opened sits over everything and has the keys.
    if let Some((view, _)) = &app.view {
        let (vw, vh) = overlay::view_room(w, rows.len());
        let drawn = view.0.draw(vw, vh, &lk);
        let open = if app.picker.is_none() { opening } else { crate::render::motion::Reveal::OPEN };
        cursor = overlay::draw_view(&mut rows, &drawn, w, &open, &lk);
    }
    // So does an open picker.
    if let Some(picker) = &app.picker {
        let body = picker.rows(crate::render::sheet::sheet_width(w.saturating_sub(2)), overlay::picker_room(height), &lk);
        overlay::draw_rows(&mut rows, &body, w, &opening, &lk);
        cursor = None;
    }
    (Frame { rows, cursor }, chat_h)
}

/// The fewest chat rows that leave room for the narrow terminal's strips.
const STRIPS_MIN_CHAT: usize = 10;
