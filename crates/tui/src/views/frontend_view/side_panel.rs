//! The side panel of the full-screen layout: 34 columns to the right of the chat, behind a
//! dashed rule, with what a glance looks for: THIS TURN (where the last turn went, why and
//! what it cost) or the TEAM (the planner and its workers), the PLANS each subscription has
//! used, and how full the CONTEXT is. Under [`MIN_COLS`] it folds into two one-line strips:
//! the team above the chat and the plans above the input.
//!
//! Only facts the app already has are shown; a section with nothing to say is left out.

use std::time::Instant;

use crate::app::screen_state::{App, WorkerChip};
use crate::render::look::{meter, section, Look};
use crate::render::width::pad_to_width;
use crate::render::{display_width, human_count, human_duration, short_reason, truncate_to_width, SummaryFacts};

/// The panel's width.
pub(super) const PANEL: usize = 34;
/// The narrowest terminal that gets the panel; narrower ones get the strips.
pub(super) const MIN_COLS: usize = 110;
/// The gap around the dashed rule: ` ┊ `.
const GAP: usize = 3;
/// The label column of the THIS TURN facts (`tokens  41k in`).
const LABEL: usize = 8;
/// The most workers listed in the panel; the rest are counted.
const WORKER_ROWS: usize = 6;

/// Whether a terminal `cols` wide has room for the panel.
pub(super) fn has_panel(cols: usize) -> bool {
    cols >= MIN_COLS
}

/// The columns the chat is laid out in, full screen, for a terminal `cols` wide: one short of
/// the terminal, less the panel and its rule when there is room for them.
pub fn chat_width(cols: usize) -> usize {
    let w = cols.saturating_sub(1).max(20);
    if has_panel(cols) {
        w - PANEL - GAP
    } else {
        w
    }
}

/// `chat` rows (each cut to `cw`) with the panel beside them, behind the dashed rule.
pub(super) fn beside(chat: Vec<String>, panel: &[String], cw: usize, lk: &Look) -> Vec<String> {
    let bar = format!(" {} ", lk.rule_ink("┊"));
    chat.into_iter()
        .enumerate()
        .map(|(i, row)| {
            let side = panel.get(i).map(String::as_str).unwrap_or_default();
            format!("{}{bar}{side}", pad_to_width(&truncate_to_width(&row, cw), cw))
        })
        .collect()
}

/// The panel's rows, each at most [`PANEL`] columns.
pub(super) fn panel_rows(app: &App, now: Instant, lk: &Look) -> Vec<String> {
    let mut rows = vec![String::new()];
    if app.workers.is_empty() {
        rows.extend(this_turn(app, now, lk));
    } else {
        rows.extend(team(app, now, lk));
    }
    for block in [plans(app, lk), context(app, lk)] {
        if !block.is_empty() {
            rows.push(String::new());
            rows.extend(block);
        }
    }
    if app.last_route.is_some() && app.workers.is_empty() {
        rows.push(String::new());
        rows.push(lk.faint("/why for the whole decision"));
    }
    rows.into_iter().map(|r| truncate_to_width(&r, PANEL)).collect()
}

/// `0:42`, `12:05`: how long something has run.
fn clock(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

/// `claude · opus-5-5` → `claude opus-5-5`: who a label names, without the dot.
fn who(label: &str) -> String {
    label.replace(" · ", " ")
}

/// The planner's name: who the running turn went to, else where the last one went.
fn planner(app: &App) -> String {
    let running = app.working.as_ref().map(|w| w.label.as_str()).filter(|l| *l != "thinking");
    let routed = app.last_route.as_ref().map(|r| if r.model.is_empty() { r.provider.clone() } else { r.model.clone() });
    running.map(|l| l.rsplit(" · ").next().unwrap_or(l).to_string()).or(routed).unwrap_or_else(|| "planner".to_string())
}

/// A fact row: `tokens  41k in · 1.2k out`.
fn fact(label: &str, value: &str, lk: &Look) -> String {
    format!("{}{}", lk.faint(&pad_to_width(label, LABEL)), lk.ink(value))
}

/// The task and how sure the router was, from its long reason: `task: hard_debug (0.91) → …`
/// gives `hard debug · 91% sure`.
fn task_line(reason: &str) -> Option<String> {
    let head = reason.trim().strip_prefix("task:")?.trim_start();
    let head = head.split("; ").next().unwrap_or(head).split(" → ").next().unwrap_or(head).trim();
    let (name, sure) = match head.split_once(" (") {
        Some((name, paren)) => (name, paren.trim_end_matches(')').trim().parse::<f64>().ok()),
        None => (head, None),
    };
    let name = name.trim().replace('_', " ");
    if name.is_empty() {
        return None;
    }
    Some(match sure {
        Some(v) => format!("{name} · {}% sure", (v.clamp(0.0, 1.0) * 100.0).round() as u32),
        None => name,
    })
}

/// Why the router chose, without the task: the clauses after the first `; `, shortened.
fn why_line(reason: &str) -> Option<String> {
    let r = reason.trim();
    let tail = if r.starts_with("task:") { r.split_once("; ").map(|(_, t)| t)? } else { r };
    Some(short_reason(tail)).filter(|s| !s.is_empty())
}

/// THIS TURN: the running turn, or where the last one went, why, and what it cost.
fn this_turn(app: &App, now: Instant, lk: &Look) -> Vec<String> {
    let mut rows = vec![section("this turn", "", PANEL, lk)];
    if let Some(work) = &app.working {
        let label = if work.label == "thinking" { "thinking".to_string() } else { who(&work.label) };
        rows.push(format!("{} {}", lk.ink("●"), lk.ink(&label)));
        rows.push(lk.secondary(&super::doing(work.activity.as_deref())));
        rows.push(String::new());
        rows.push(fact("time", &human_duration(now.duration_since(work.started).as_millis() as u64), lk));
        return rows;
    }
    let Some(t) = &app.last_turn else {
        rows.push(lk.faint("no turn yet"));
        return rows;
    };
    let route = app.last_route.as_ref().filter(|r| r.provider == t.provider);
    let name = if t.model.is_empty() { t.provider.clone() } else { format!("{} {}", t.provider, t.model) };
    let mark = if t.cancelled {
        lk.alert("■ ")
    } else if t.ok {
        String::new()
    } else {
        lk.alert("✗ ")
    };
    if !name.is_empty() {
        rows.push(format!("{mark}{}", lk.ink(&name)));
    }
    for line in route.into_iter().flat_map(|r| [task_line(&r.reason), why_line(&r.reason)]).flatten() {
        rows.push(lk.secondary(&line));
    }
    rows.push(String::new());
    rows.extend(costs(t, lk));
    rows
}

/// The time, tokens, cache and plan rows of a finished turn; zeros are left out.
fn costs(t: &SummaryFacts, lk: &Look) -> Vec<String> {
    let mut rows = vec![fact("time", &human_duration(t.elapsed_ms), lk)];
    if t.in_tokens > 0 || t.out_tokens > 0 {
        rows.push(fact("tokens", &format!("{} in · {} out", human_count(t.in_tokens), human_count(t.out_tokens)), lk));
    }
    if t.in_tokens > 0 && t.cached_tokens > 0 {
        let pct = (t.cached_tokens.min(t.in_tokens) * 100 + t.in_tokens / 2) / t.in_tokens;
        rows.push(fact("cache", &format!("{pct}% read"), lk));
    }
    if let Some((who, used)) = &t.plan {
        rows.push(fact("plan", &format!("{}% of {who}", (used.clamp(0.0, 1.0) * 100.0).round() as u32), lk));
    }
    rows
}

/// A worker's mark and the word for its state: `▶` running, `◆ review` waiting for you.
fn worker_mark(wk: &WorkerChip, lk: &Look) -> String {
    if wk.running {
        lk.ink("▶")
    } else {
        lk.decide("◆")
    }
}

/// The session's title and TEAM: the planner and each worker, with what a running one is doing
/// under it.
fn team(app: &App, now: Instant, lk: &Look) -> Vec<String> {
    let mut rows = Vec::new();
    let boss = planner(app);
    if let Some(name) = &app.session_name {
        rows.push(lk.strong(name));
        let n = app.workers.len();
        rows.push(lk.faint(&format!("{boss} · {n} worker{}", if n == 1 { "" } else { "s" })));
        rows.push(String::new());
    }
    let live = app.workers.iter().filter(|w| w.running).count();
    rows.push(section("team", &if live > 0 { format!("{live} live") } else { String::new() }, PANEL, lk));
    let line = |mark: String, name: &str, role: &str, time: &str, paint: &dyn Fn(&str) -> String| {
        let name = pad_to_width(&truncate_to_width(name, 11), 12);
        let left = format!("{name}{}", pad_to_width(&truncate_to_width(role, 9), 10));
        format!("{mark} {}{}", paint(&left), lk.secondary(time))
    };
    let (mark, time) = match &app.working {
        Some(w) => (lk.ink("●"), clock(now.duration_since(w.started).as_millis() as u64)),
        None => (lk.ink("✓"), String::new()),
    };
    rows.push(line(mark, &boss, "planner", &time, &|s| lk.ink(s)));
    for wk in app.workers.iter().take(WORKER_ROWS) {
        let name = format!("{} {}", wk.id, wk.provider);
        if wk.running {
            rows.push(line(worker_mark(wk, lk), &name, &wk.model, &clock(wk.age_ms), &|s| lk.ink(s)));
            if let Some(doing) = wk.activity.as_deref() {
                rows.push(format!("  {}", lk.faint(&format!("└ {doing}"))));
            }
        } else {
            rows.push(line(worker_mark(wk, lk), &name, "review", "", &|s| lk.decide(s)));
        }
    }
    if app.workers.len() > WORKER_ROWS {
        rows.push(lk.faint(&format!("  … and {} more", app.workers.len() - WORKER_ROWS)));
    }
    rows
}

/// What a subscription has left, as a meter and a percentage, the time left on a cooldown, or
/// its credit; `None` when nothing is known.
fn plan_value(p: &crate::app::screen_state::ProviderChip, lk: &Look) -> Option<String> {
    match (&p.cooling, p.used, &p.credit) {
        (Some(left), _, _) => Some(lk.alert(&format!("■ cooling {left}"))),
        (None, Some(u), _) => Some(format!("{} {}", meter(u, lk), lk.secondary(&format!("{:>4}", format!("{u}%"))))),
        (None, None, Some(c)) => Some(lk.secondary(c)),
        _ => None,
    }
}

/// PLANS: each subscription's plan window as a dot meter, `claude ●●●●○○○○○○  42%`.
fn plans(app: &App, lk: &Look) -> Vec<String> {
    let known: Vec<String> = app
        .providers
        .iter()
        .filter_map(|p| plan_value(p, lk).map(|v| format!("{}{v}", lk.ink(&pad_to_width(&truncate_to_width(&p.name, 9), 10)))))
        .collect();
    if known.is_empty() {
        return Vec::new();
    }
    let mut rows = vec![section("plans", "", PANEL, lk)];
    rows.extend(known);
    rows
}

/// CONTEXT: how full the model's window is, and how many tokens that is.
fn context(app: &App, lk: &Look) -> Vec<String> {
    let Some(pct) = app.context else { return Vec::new() };
    let mut rows = vec![section("context", &format!("{pct}%"), PANEL, lk)];
    match app.context_tokens {
        Some(n) => rows.push(lk.ink(&format!("{} tokens", thousands(n)))),
        None => rows.push(meter(pct, lk)),
    }
    if pct >= 80 {
        rows.push(lk.faint("/compact to make room"));
    }
    rows
}

/// `41203` → `41,203`.
fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The team strip above the chat on a narrow terminal, `● opus 1:12   ▶ w1 0:42   ◆ w0`,
/// over a dashed rule. Nothing when no worker is open.
pub(super) fn team_strip(app: &App, now: Instant, w: usize, lk: &Look) -> Vec<String> {
    if app.workers.is_empty() {
        return Vec::new();
    }
    let mut parts = Vec::new();
    if let Some(work) = &app.working {
        parts.push(format!("{} {}", lk.ink("●"), lk.strong(&format!("{} {}", planner(app), clock(now.duration_since(work.started).as_millis() as u64)))));
    }
    for wk in &app.workers {
        parts.push(if wk.running {
            format!("{} {}", worker_mark(wk, lk), lk.secondary(&format!("{} {}", wk.id, clock(wk.age_ms))))
        } else {
            format!("{} {}", worker_mark(wk, lk), lk.decide(&wk.id))
        });
    }
    vec![strip(&parts, w), dashed_rule(w, lk)]
}

/// The plans strip above the input on a narrow terminal, `claude 42%   codex 18%   agy 7%`,
/// under a dashed rule. Nothing when no plan is known.
pub(super) fn plans_strip(app: &App, w: usize, lk: &Look) -> Vec<String> {
    let parts: Vec<String> = app
        .providers
        .iter()
        .filter_map(|p| {
            let v = match (&p.cooling, p.used, &p.credit) {
                (Some(left), _, _) => lk.alert(&format!("■ {left}")),
                (None, Some(u), _) => lk.secondary(&format!("{u}%")),
                (None, None, Some(c)) => lk.secondary(c),
                _ => return None,
            };
            Some(format!("{} {v}", lk.secondary(&p.name)))
        })
        .collect();
    if parts.is_empty() {
        return Vec::new();
    }
    vec![dashed_rule(w, lk), strip(&parts, w)]
}

/// Pieces on one row, three spaces apart; those that do not fit are left off whole.
fn strip(parts: &[String], w: usize) -> String {
    let mut row = String::new();
    for p in parts {
        let sep = if row.is_empty() { "" } else { "   " };
        if display_width(&row) + display_width(sep) + display_width(p) > w {
            break;
        }
        row.push_str(sep);
        row.push_str(p);
    }
    row
}

/// The dashed rule that sets a strip apart from the chat.
fn dashed_rule(w: usize, lk: &Look) -> String {
    crate::render::look::dashed(w, lk)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_task_line_says_how_sure_the_router_was() {
        assert_eq!(task_line("task: hard_debug (0.91) → codex gpt; first turn").as_deref(), Some("hard debug · 91% sure"));
        assert_eq!(task_line("task: explain → claude").as_deref(), Some("explain"));
        assert_eq!(task_line("pinned provider codex"), None);
        assert_eq!(why_line("task: explain (0.9) → claude sonnet; first turn").as_deref(), Some("first turn"));
        assert_eq!(why_line("task: explain (0.9) → claude sonnet"), None);
    }

    #[test]
    fn thousands_are_grouped() {
        assert_eq!(thousands(41_203), "41,203");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1_000_000), "1,000,000");
    }

    #[test]
    fn the_chat_gives_way_to_the_panel_only_when_there_is_room() {
        assert_eq!(chat_width(140), 139 - PANEL - GAP);
        assert_eq!(chat_width(109), 108);
        assert!(has_panel(110) && !has_panel(109));
    }
}
