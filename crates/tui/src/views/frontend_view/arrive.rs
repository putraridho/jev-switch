//! How the team and the plans move when they change (see [`crate::render::motion`]): a new
//! worker's row flashes once and inks in, a row whose state changed inks in again, a worker ready
//! to review blinks its mark twice, a plan that hits its limit blinks three times, a plan meter
//! moves a dot at a time, and a side-panel section draws its rule as it appears. The painters
//! draw the final state; these only say how it shows a moment after the change.

use std::time::Instant;

use crate::app::screen_state::App;
use crate::render::look::Look;
use crate::render::motion::{mask_cells, Edge, LIMIT_BLINKS, REVIEW_BLINKS, FLASH};
use crate::render::strip_ansi;

/// Worker `id`'s painted `row` as it shows at `now`: in reverse video for a moment when the
/// worker just joined, then inking in; inking in again when its state changed.
pub(super) fn worker_row(app: &App, id: &str, row: &str, now: Instant, lk: &Look) -> String {
    let key = format!("worker:{id}");
    let Some(since) = app.moved(&key, now) else { return row.to_string() };
    let joined = app.moments.before(&key).is_empty();
    if joined && app.motion.flash(since) {
        return lk.style.reverse(&strip_ansi(row));
    }
    let since = if joined { since.saturating_sub(FLASH) } else { since };
    app.motion.ink_row(row, since, lk)
}

/// Whether worker `id`'s mark shows at `now`: it blinks twice as the worker becomes ready.
pub(super) fn review_mark_shown(app: &App, id: &str, now: Instant) -> bool {
    match app.ready_since.get(id) {
        Some(at) if !app.motion.is_still() => app.motion.blink(now.saturating_duration_since(*at), REVIEW_BLINKS),
        _ => true,
    }
}

/// `row` with its mark (the cell at column `at`) blanked while it blinks off.
pub(super) fn blink_mark(row: &str, at: usize, shown: bool) -> String {
    if shown {
        row.to_string()
    } else {
        mask_cells(row, |from, _| from != at)
    }
}

/// Whether plan `name`'s limit shows at `now`: it blinks three times as the plan hits it.
pub(super) fn limit_shown(app: &App, name: &str, now: Instant) -> bool {
    app.moved(&format!("limit:{name}"), now).is_none_or(|since| app.motion.blink(since, LIMIT_BLINKS))
}

/// How many of plan `name`'s meter dots show at `now`, on its way to `to`.
pub(super) fn plan_dots(app: &App, name: &str, to: usize, now: Instant) -> usize {
    let key = format!("plan:{name}");
    match app.moved(&key, now) {
        Some(since) => app.motion.fill(app.moments.before(&key).parse().unwrap_or(to), to, since),
        None => to,
    }
}

/// A side-panel section's `rows` as they show at `now`: as the section appears, its rule draws
/// out from the label and its rows ink in.
pub(super) fn section(app: &App, name: &str, rows: &mut [String], width: usize, now: Instant, lk: &Look) {
    app.reveal(&format!("section:{name}"), now).rows(rows, width, Edge::Left, lk);
}
