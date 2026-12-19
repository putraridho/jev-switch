//! The side panel of the full-screen layout: 34 columns to the right of the chat, behind a
//! dashed rule, with what a glance looks for: THIS TURN (where the last turn went, why and
//! what it cost) or the TEAM (the planner and its workers), the PLANS each subscription has
//! used, and how full the CONTEXT is. Under [`MIN_COLS`] it folds into two one-line strips:
//! the team above the chat and the plans above the input.
//!
//! Only facts the app already has are shown; a section with nothing to say is left out.

use std::time::Instant;

use crate::app::screen_state::App;
use crate::views::screen_selection::Pane;
use crate::views::team;
use crate::render::look::{dots, meter, section, Look, Role};
use crate::render::width::pad_to_width;
use crate::render::status::working_time;
use crate::render::{display_width, human_count, human_duration, short_reason, truncate_to_width, SummaryFacts};

/// The panel's width.
pub(super) const PANEL: usize = 34;
/// The narrowest terminal that gets the panel; narrower ones get the strips.
pub(super) const MIN_COLS: usize = 110;
/// The gap around the dashed rule: ` ┊ `.
pub(super) const GAP: usize = 3;
/// The label column of the THIS TURN facts (`tokens  41k in`).
const LABEL: usize = 8;
/// The narrowest and widest name column of a PLANS row (`claude  ●●●●○○○○○○  42%`): the
/// longest name and two spaces, within these.
const NAME: (usize, usize) = (8, 13);
/// The most workers listed in the panel; the rest are counted.
const WORKER_ROWS: usize = 6;

/// Whether a terminal `cols` wide has room for the panel.
pub fn has_panel(cols: usize) -> bool {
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

/// `chat` rows (each already cut to `cw`) with the panel beside them, behind the dashed rule.
/// Each row is measured once and padded once; a row wider than `cw` is cut.
pub(super) fn beside(chat: Vec<String>, panel: &[String], cw: usize, lk: &Look) -> Vec<String> {
    let bar = format!(" {} ", lk.rule_ink("┊"));
    chat.into_iter()
        .enumerate()
        .map(|(i, row)| {
            let side = panel.get(i).map(String::as_str).unwrap_or_default();
            let used = display_width(&row);
            let mut row = if used > cw { pad_to_width(&truncate_to_width(&row, cw), cw) } else { row };
            row.reserve(cw.saturating_sub(used) + bar.len() + side.len());
            row.extend(std::iter::repeat_n(' ', cw.saturating_sub(used)));
            row.push_str(&bar);
            row.push_str(side);
            row
        })
        .collect()
}

/// `chat` rows (`w` columns) with the panel beside them while it folds or unfolds: only its
/// first `shown` columns, behind the dashed rule, at the right edge. The chat keeps its place
/// and is only cut where the panel covers it, so nothing shifts sideways.
pub(super) fn folding(chat: Vec<String>, panel: &[String], shown: usize, w: usize, lk: &Look) -> Vec<String> {
    let shown = shown.min(w.saturating_sub(GAP));
    let panel: Vec<String> = panel.iter().map(|r| truncate_to_width(r, shown)).collect();
    beside(chat, &panel, folding_chat_width(shown, w), lk)
}

/// The columns the chat keeps while `shown` columns of the panel show in a `w` column screen.
pub(super) fn folding_chat_width(shown: usize, w: usize) -> usize {
    w - shown.min(w.saturating_sub(GAP)) - GAP
}

/// The two panes of `height` rows from row `top` that [`beside`] lays out: the chat in its
/// first `cw` columns, and the panel after the rule.
pub(super) fn panes(top: usize, height: usize, cw: usize) -> [Pane; 2] {
    let bottom = top + height;
    [Pane { top, bottom, left: 0, right: cw }, Pane { top, bottom, left: cw + GAP, right: usize::MAX }]
}

/// The panel's rows, each at most [`PANEL`] columns and at most `height` of them. When the
/// panel is taller, the TEAM gives way first (the activity rows, then workers, counted in
/// `… and N more`) so PLANS and CONTEXT stay; what still does not fit ends in `…`.
pub(super) fn panel_rows(app: &App, now: Instant, height: usize, lk: &Look) -> Vec<String> {
    let mut below = Vec::new();
    for (name, mut block) in [("plans", plans(app, now, lk)), ("context", context(app, lk))] {
        super::arrive::section(app, name, &mut block, PANEL, now, lk);
        if !block.is_empty() {
            below.push(String::new());
            below.extend(block);
        }
    }
    if app.last_route.is_some() && app.workers.is_empty() {
        below.push(String::new());
        below.push(format!("{}{}", lk.strong("/why"), lk.secondary(" shows the whole decision")));
    }
    let mut rows = vec![String::new()];
    let (name, mut block) = if app.workers.is_empty() { ("this turn", this_turn(app, now, lk)) } else { ("team", team(app, now, height.saturating_sub(1 + below.len()), lk)) };
    super::arrive::section(app, name, &mut block, PANEL, now, lk);
    rows.extend(block);
    rows.extend(below);
    if rows.len() > height {
        rows.truncate(height.saturating_sub(1));
        if height > 0 {
            rows.push(lk.faint("…"));
        }
    }
    rows.into_iter().map(|r| truncate_to_width(&r, PANEL)).collect()
}

use crate::render::text::elapsed_clock as clock;

/// `claude · opus-5-5` → `claude opus-5-5`: who a label names, without the dot.
fn who(label: &str) -> String {
    label.replace(" · ", " ")
}

/// The planner's name: who the running turn went to, else where the last one went.
pub(super) fn planner(app: &App) -> String {
    let running = app.working.as_ref().map(|w| w.label.as_str()).filter(|l| *l != "thinking");
    let routed = app.last_route.as_ref().map(|r| if r.model.is_empty() { r.provider.clone() } else { r.model.clone() });
    running.map(|l| l.rsplit(" · ").next().unwrap_or(l).to_string()).or(routed).unwrap_or_else(|| "planner".to_string())
}

/// The provider the planner runs on (`claude`): the running turn's, else the last one's.
fn planner_provider(app: &App) -> Option<String> {
    let running = app.working.as_ref().map(|w| w.label.as_str()).filter(|l| *l != "thinking" && !l.is_empty());
    running.map(|l| l.split(" · ").next().unwrap_or(l).to_string()).or_else(|| app.last_route.as_ref().map(|r| r.provider.clone())).filter(|p| !p.is_empty())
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
    if let Some(since) = app.waiting_since() {
        if let Some(work) = app.working.as_ref().filter(|w| w.label != "thinking") {
            rows.push(lk.ink(&who(&work.label)));
            rows.push(String::new());
        }
        rows.push(lk.decide(&format!("◆ waiting for you · {}", clock(now.saturating_duration_since(since).as_millis() as u64))));
        return rows;
    }
    if let Some(work) = &app.working {
        let label = if work.label == "thinking" { "thinking".to_string() } else { who(&work.label) };
        rows.push(format!("{} {}", lk.ink("●"), lk.ink(&label)));
        rows.push(super::activity::doing_row(work.activity.as_deref(), lk));
        rows.push(String::new());
        rows.push(fact("time", &working_time(now.duration_since(work.started)), lk));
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
        rows.extend(wrapped_secondary(&line, lk));
    }
    rows.push(String::new());
    rows.extend(costs(t, lk));
    rows
}

/// The most rows one reason takes in the panel.
const REASON_ROWS: usize = 3;

/// `text` wrapped to the panel in secondary ink, in at most [`REASON_ROWS`] rows (the last
/// ends in `…` when cut), so a long reason is read and not cut off at the edge.
fn wrapped_secondary(text: &str, lk: &Look) -> Vec<String> {
    let mut parts = crate::render::wrap_to_width(text, PANEL);
    if parts.len() > REASON_ROWS {
        parts.truncate(REASON_ROWS);
        if let Some(last) = parts.last_mut() {
            *last = truncate_to_width(&format!("{}…", last.trim_end()), PANEL);
        }
    }
    parts.iter().map(|p| lk.secondary(p)).collect()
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
    if let Some(added) = crate::render::summary::plan_added_text(t) {
        rows.push(fact("plan", &added, lk));
    } else if let Some((who, window, used)) = &t.plan {
        rows.push(fact("plan", &format!("{}% of {who} {window}", (used.clamp(0.0, 1.0) * 100.0).round() as u32), lk));
    }
    rows
}

/// The session's title and TEAM: the planner and each worker, with what a running one is doing
/// under it, in at most `budget` rows when it can: without the activity rows, then with fewer
/// workers listed.
fn team(app: &App, now: Instant, budget: usize, lk: &Look) -> Vec<String> {
    let most = app.workers.len().min(WORKER_ROWS);
    let tries = std::iter::once((most, true)).chain((0..=most).rev().map(|n| (n, false)));
    tries.map(|(n, doing)| team_rows(app, now, n, doing, lk)).find(|rows| rows.len() <= budget).unwrap_or_else(|| team_rows(app, now, 0, false, lk))
}

/// [`team`] with `listed` workers, and with their activity rows when `doing`.
fn team_rows(app: &App, now: Instant, listed: usize, doing: bool, lk: &Look) -> Vec<String> {
    use kael_orchestration::domain::worker_part::WorkerState;
    let mut rows = Vec::new();
    let boss = planner(app);
    if let Some(name) = &app.session_name {
        rows.push(lk.strong(name));
        let n = app.workers.iter().filter(|w| w.status() != WorkerState::Failed).count();
        let noun = if app.workers.iter().any(|w| !w.part.title.is_empty()) { "part" } else { "worker" };
        rows.push(lk.faint(&format!("{boss} · {n} {noun}{}", if n == 1 { "" } else { "s" })));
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
    rows.push(line(mark, "planner", &planner_provider(app).unwrap_or_default(), &time, &|s| lk.ink(s)));
    let under = |text: &str| format!("  {}", lk.faint(&format!("└ {text}")));
    for wk in app.workers.iter().take(listed) {
        let first = rows.len();
        let name = team::who(wk);
        let state = wk.status();
        let mark = team::mark(state, lk);
        match state {
            WorkerState::Running => {
                rows.push(line(mark, &name, wk.role(), &clock(wk.age_ms), &|s| lk.ink(s)));
                if wk.asks {
                    rows.push(format!("  {}", lk.alert("└ asks you · ctrl t to answer")));
                } else if wk.away.is_some() {
                    rows.push(format!("  {}", lk.decide("└ ran on while you were away")));
                } else if doing {
                    if let Some(t) = team::took_over_line(wk) {
                        rows.push(under(&t));
                    } else if let Some(what) = wk.activity.as_deref() {
                        rows.push(under(what));
                    }
                }
            }
            WorkerState::Starting => {
                rows.push(line(mark, &name, "starting", "", &|s| lk.faint(s)));
                if doing {
                    rows.push(under(&format!("opening {} session", wk.provider)));
                }
            }
            WorkerState::Done => {
                rows.push(line(mark, &name, wk.role(), "done", &|s| lk.decide(s)));
                if wk.away.is_some() {
                    rows.push(format!("  {}", lk.decide("└ finished while you were away")));
                }
            }
            WorkerState::Failed => rows.push(line(mark, &name, "failed", &clock(wk.age_ms), &|s| lk.alert(&lk.style.strike(s)))),
            WorkerState::Stopped => {
                rows.push(line(mark, &name, wk.role(), "stopped", &|s| lk.alert(s)));
                if wk.away.is_some() {
                    rows.push(under("stopped while you were away"));
                }
            }
        }
        for row in &mut rows[first..] {
            *row = super::arrive::worker_row(app, &wk.id, row, now, lk);
        }
        rows[first] = super::arrive::blink_mark(&rows[first], 0, state != WorkerState::Done || super::arrive::review_mark_shown(app, &wk.id, now));
    }
    if app.workers.len() > listed {
        rows.push(lk.faint(&format!("  … and {} more", app.workers.len() - listed)));
    }
    for c in team::shared_files(&app.workers) {
        rows.push(String::new());
        rows.push(lk.decide(&format!("◆ {} both changed", c.workers.join(" and "))));
        rows.push(under(&c.path));
    }
    rows
}

/// What a subscription has left, as a meter and a percentage, the time left on a cooldown, or
/// its credit; `None` when nothing is known. A plan percentage names its window (`42% 5h`).
fn plan_value(p: &crate::app::screen_state::ProviderChip, name_w: usize, shown: usize, lk: &Look) -> Option<String> {
    match (&p.cooling, p.used, &p.credit) {
        (Some(left), _, _) => {
            let meter = dots(10, 10, Role::Alert, lk);
            let room = PANEL - name_w - 11;
            let says = [format!("cools in {left}"), format!("cools {left}")].into_iter().find(|t| display_width(t) <= room).unwrap_or_else(|| format!("cools {left}"));
            Some(format!("{meter} {}", lk.alert(&says)))
        }
        (None, Some(u), _) => {
            let window = p.window.as_deref().map(|w| format!(" {w}")).unwrap_or_default();
            Some(format!("{} {}{}", dots(shown, 10, Role::Ink, lk), lk.secondary(&format!("{:>4}", format!("{u}%"))), lk.secondary(&window)))
        }
        (None, None, Some(c)) => Some(lk.secondary(c)),
        _ => None,
    }
}

/// PLANS: each subscription's plan window as a dot meter, `claude ●●●●○○○○○○  42% 5h`, and
/// the second window on its own row when the CLI reported one, then `shared with ChatGPT` when
/// another product draws from the same allowance. A plan that just hit its
/// limit blinks it three times; a meter that moved fills a dot at a time.
/// A credit too long for the rest of the row (`$-0.26 left (unavailable)`) goes on a row under
/// the name, indented, instead of being cut off at the edge.
fn plans(app: &App, now: Instant, lk: &Look) -> Vec<String> {
    let longest = app.providers.iter().map(|p| display_width(&p.name)).max().unwrap_or(0);
    let name_w = (longest + 2).clamp(NAME.0, NAME.1);
    let mut known: Vec<String> = Vec::new();
    for p in &app.providers {
        let shown = super::arrive::plan_dots(app, &p.name, p.used.map_or(0, crate::render::look::meter_dots), now);
        let Some(value) = plan_value(p, name_w, shown, lk) else { continue };
        if let (None, None, Some(credit)) = (&p.cooling, p.used, &p.credit) {
            if display_width(credit) > PANEL - name_w {
                known.push(lk.ink(&truncate_to_width(&p.name, PANEL)));
                known.push(format!("  {}", lk.secondary(&truncate_to_width(credit, PANEL - 2))));
                continue;
            }
        }
        let value = if super::arrive::limit_shown(app, &p.name, now) { value } else { " ".repeat(display_width(&value)) };
        known.push(format!("{}{value}", lk.ink(&pad_to_width(&truncate_to_width(&p.name, name_w - 1), name_w))));
        if let Some((used, window)) = &p.other {
            let meter = dots(crate::render::look::meter_dots(*used), 10, Role::Ink, lk);
            known.push(format!("{}{} {}{}", " ".repeat(name_w), meter, lk.secondary(&format!("{:>4}", format!("{used}%"))), lk.secondary(&format!(" {window}"))));
        }
        if let (Some(with), None) = (p.shared, &p.cooling) {
            known.push(format!("{}{}", " ".repeat(name_w), lk.faint(&truncate_to_width(&format!("shared with {with}"), PANEL - name_w))));
        }
    }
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
        Some(n) => rows.push(lk.ink(&format!("{} tokens", crate::render::grouped(n)))),
        None => rows.push(meter(pct, lk)),
    }
    if pct >= 80 {
        rows.push(lk.faint("/compact to make room"));
    }
    rows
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
        use kael_orchestration::domain::worker_part::WorkerState;
        let state = wk.status();
        let id = wk.short_id();
        let mark = team::mark(state, lk);
        let mark = super::arrive::blink_mark(&mark, 0, state != WorkerState::Done || super::arrive::review_mark_shown(app, &wk.id, now));
        let part = match state {
            WorkerState::Running if wk.asks => format!("{mark} {} {}", lk.secondary(&id), lk.alert("asks you")),
            WorkerState::Running => format!("{mark} {}", lk.secondary(&format!("{id} {}", clock(wk.age_ms)))),
            WorkerState::Starting => format!("{mark} {}", lk.faint(&id)),
            WorkerState::Done => format!("{mark} {}", lk.decide(&id)),
            WorkerState::Failed => format!("{mark} {}", lk.alert(&lk.style.strike(&id))),
            WorkerState::Stopped => format!("{mark} {}", lk.alert(&id)),
        };
        let part = if wk.away.is_some() && !wk.asks { format!("{part} {}", lk.decide("away")) } else { part };
        parts.push(super::arrive::worker_row(app, &wk.id, &part, now, lk));
    }
    let key = crate::render::look::keys(&[("ctrl t", "watch")], w, lk);
    let room = w.saturating_sub(display_width(&key) + 3);
    let row = if room >= 20 { super::layout::spread(&strip(&parts, room), &key, w) } else { strip(&parts, w) };
    let mut rows = vec![row, crate::render::look::dashed(w, lk)];
    if let Some(since) = app.moved("section:team", now) {
        rows = rows.iter().map(|r| app.motion.ink_row(r, since, lk)).collect();
    }
    rows
}

/// The plans strip above the input on a narrow terminal, `claude 42%   codex 18%   agy 7%`,
/// under a dashed rule. Nothing when no plan is known.
pub(super) fn plans_strip(app: &App, now: Instant, w: usize, lk: &Look) -> Vec<String> {
    let parts: Vec<String> = app
        .providers
        .iter()
        .filter_map(|p| {
            let v = match (&p.cooling, p.used, &p.credit) {
                (Some(left), _, _) if !super::arrive::limit_shown(app, &p.name, now) => " ".repeat(display_width(&format!("■ cools in {left}"))),
                (Some(left), _, _) => lk.alert(&format!("■ cools in {left}")),
                (None, Some(u), _) => {
                    let window = p.window.as_deref().map(|w| format!(" {w}")).unwrap_or_default();
                    let other = p.other.as_ref().map(|(o, ow)| format!(" {o}% {ow}")).unwrap_or_default();
                    lk.secondary(&format!("{u}%{window}{other}"))
                }
                (None, None, Some(c)) => lk.secondary(c),
                _ => return None,
            };
            Some(format!("{} {v}", lk.secondary(&p.name)))
        })
        .collect();
    if parts.is_empty() {
        return Vec::new();
    }
    vec![crate::render::look::dashed(w, lk), strip(&parts, w)]
}

/// Pieces on one row, three spaces apart. Those that do not fit are left off whole and counted
/// at the end, `+2`; a first piece wider than the row is cut instead.
fn strip(parts: &[String], w: usize) -> String {
    const SEP: usize = 3;
    let widths: Vec<usize> = parts.iter().map(|p| display_width(p)).collect();
    let more = |shown: usize| if shown < parts.len() { format!("+{}", parts.len() - shown) } else { String::new() };
    let mut shown = 0;
    let mut used = 0;
    while shown < parts.len() {
        let next = used + if shown == 0 { 0 } else { SEP } + widths[shown];
        let tail = more(shown + 1);
        if next + if tail.is_empty() { 0 } else { SEP + tail.len() } > w {
            break;
        }
        used = next;
        shown += 1;
    }
    if shown == 0 {
        let Some(first) = parts.first() else { return String::new() };
        let tail = more(1);
        let room = if tail.is_empty() { w } else { w.saturating_sub(SEP + tail.len()) };
        return if tail.is_empty() || room == 0 { truncate_to_width(first, w) } else { format!("{}   {tail}", truncate_to_width(first, room)) };
    }
    let mut row = parts[..shown].join("   ");
    let tail = more(shown);
    if !tail.is_empty() {
        row.push_str("   ");
        row.push_str(&tail);
    }
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_reason_wraps_in_the_panel_up_to_three_rows() {
        let lk = Look::new(crate::render::Style::off());
        let rows = wrapped_secondary("claude-sonnet-5-5 takes this at full effort: its 281K token cache is warm, and it moves up if the check fails or you correct it", &lk);
        assert_eq!(rows.len(), 3, "{rows:?}");
        assert!(rows.iter().all(|r| display_width(r) <= PANEL) && rows[2].ends_with('…'), "{rows:?}");
        let rows = wrapped_secondary("explain · first turn", &lk);
        assert_eq!(rows, vec!["explain · first turn".to_string()]);
    }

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
        assert_eq!(crate::render::grouped(41_203), "41,203");
        assert_eq!(crate::render::grouped(999), "999");
        assert_eq!(crate::render::grouped(1_000_000), "1,000,000");
    }

    #[test]
    fn the_chat_gives_way_to_the_panel_only_when_there_is_room() {
        assert_eq!(chat_width(140), 139 - PANEL - GAP);
        assert_eq!(chat_width(109), 108);
        assert!(has_panel(110) && !has_panel(109));
    }

    #[test]
    fn a_plan_percentage_names_its_window() {
        use crate::app::screen_state::ProviderChip;
        use crate::render::look::Look;
        use crate::render::Style;
        let lk = Look::new(Style::off());
        let p = ProviderChip { shared: None, name: "codex".into(), used: Some(71), window: Some("5h".into()), other: Some((35, "week".into())), cooling: None, via: None, credit: None };
        let v = plan_value(&p, 10, 7, &lk).unwrap();
        assert!(v.contains("71%") && v.contains("5h"), "{v:?}");
    }
}
