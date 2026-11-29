//! What is happening now: the working row and the planner's workers above the box.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::layout::spread;
use crate::app::screen_state::{App, WorkerChip, Working};
use crate::render::look::{section, Look, Role};
use crate::render::motion::{Motion, REVIEW_BLINKS};
use crate::render::status::{working_meter, working_time};
use crate::render::{display_width, strip_ansi, truncate_to_width, Style};

/// What the model is doing, said as an action: `Bash cargo test` → `Running cargo test`.
pub fn doing(activity: Option<&str>) -> String {
    let (verb, rest) = doing_parts(activity);
    if rest.is_empty() { verb } else { format!("{verb} {rest}") }
}

/// [`doing`] in its two parts, the verb and what it acts on, so they can be weighted apart.
fn doing_parts(activity: Option<&str>) -> (String, String) {
    let Some(raw) = activity.map(str::trim).filter(|a| !a.is_empty()) else { return ("Thinking".to_string(), String::new()) };
    let a = raw.strip_prefix("⎿ ").unwrap_or(raw);
    let (tool, rest) = a.split_once(' ').unwrap_or((a, ""));
    let verb = match tool.to_ascii_lowercase().as_str() {
        "bash" | "shell" => "Running",
        "read" => "Reading",
        "edit" | "multiedit" => "Editing",
        "write" => "Writing",
        "grep" | "glob" | "ls" => "Searching",
        "webfetch" | "websearch" | "web_search" => "Looking up",
        "task" | "agent" | "delegate" | "spawn_agent" | "invoke_subagent" | "subagent" => "Delegating",
        t if t.ends_with("__delegate") => "Delegating",
        _ => return (a.to_string(), String::new()),
    };
    (verb.to_string(), rest.to_string())
}

/// `Running` → `running`: the working row speaks in lower case, like the design's `● planning`.
fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_lowercase().chain(c).collect(),
        None => String::new(),
    }
}

/// The working row: `● running cargo test  ●●●○○  1m 12s`. The mark and the verb in ink, what
/// it acts on in secondary, then the loop meter (a steady one when the screen keeps still) and
/// how long, faint.
pub fn working_line(work: &Working, elapsed: Duration, width: usize, style: Style) -> String {
    let lk = Look::new(style);
    let (verb, rest) = doing_parts(work.activity.as_deref());
    let what = if rest.is_empty() { lk.ink(&lower_first(&verb)) } else { format!("{} {}", lk.ink(&lower_first(&verb)), lk.secondary(&rest)) };
    // A long label gives way first: the meter and the time always stay on the row.
    let tail = format!("  {}  {}", working_meter(elapsed, &lk), lk.faint(&working_time(elapsed)));
    let room = width.saturating_sub(2 + display_width(&tail));
    truncate_to_width(&format!("{} {}{tail}", lk.ink("●"), truncate_to_width(&what, room)), width)
}

/// The key that stops the turn, as a keycap: `[esc] stop`.
fn stop_hint(lk: &Look) -> String {
    format!("{} {}", lk.keycap("esc"), lk.faint("stop"))
}

/// The working row across the live area: [`working_line`] on the left; who is working and the
/// stop keycap on the right. Who goes first when the row is short: what runs and how to stop it
/// stay.
pub(super) fn working_row(work: &Working, elapsed: Duration, w: usize, style: Style) -> String {
    let lk = Look::new(style);
    let hint = stop_hint(&lk);
    let who = if work.label == "thinking" { String::new() } else { format!("{}   ", lk.faint(&work.label)) };
    let full = display_width(&working_line(work, elapsed, usize::MAX, style)) + 2;
    let right = if full + display_width(&who) + display_width(&hint) + 2 <= w { format!("{who}{hint}") } else { hint };
    let line = working_line(work, elapsed, w.saturating_sub(display_width(&right) + 4), style);
    spread(&format!("  {line}"), &right, w)
}

/// The most workers listed by name above the box; the rest are counted.
const WORKER_ROWS: usize = 4;

/// Where a worker stands, as its mark says it (never colour alone).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WorkerMark {
    /// `▶`: running.
    Running,
    /// `◆` amber: ready for you to review.
    Review,
    /// `✓` dim: done. The live chip does not carry this yet (a worker leaves the list once
    /// landed), so only the tests draw it.
    #[allow(dead_code)]
    Done,
    /// `✗` alert: failed. Not on the live chip yet either.
    #[allow(dead_code)]
    Failed,
}

impl WorkerMark {
    fn of(chip: &WorkerChip) -> Self {
        if chip.running {
            WorkerMark::Running
        } else {
            WorkerMark::Review
        }
    }

    fn glyph(self) -> &'static str {
        match self {
            WorkerMark::Running => "▶",
            WorkerMark::Review => "◆",
            WorkerMark::Done => "✓",
            WorkerMark::Failed => "✗",
        }
    }

    /// The colour of the mark and the state word.
    fn role(self) -> Role {
        match self {
            WorkerMark::Running => Role::Ink,
            WorkerMark::Review => Role::Decide,
            WorkerMark::Done => Role::Faint,
            WorkerMark::Failed => Role::Alert,
        }
    }

    /// The colour of who and what: the whole row is amber for review and dim when done.
    fn body_role(self) -> Role {
        match self {
            WorkerMark::Running | WorkerMark::Failed => Role::Secondary,
            other => other.role(),
        }
    }
}

/// The step a running worker is on, shortly: `Bash cargo test` → `cargo test`,
/// `Read importer.md` → `read importer.md`.
fn step_words(activity: &str) -> String {
    let a = activity.trim();
    let a = a.strip_prefix("⎿ ").unwrap_or(a);
    let (tool, rest) = a.split_once(' ').unwrap_or((a, ""));
    match tool.to_ascii_lowercase().as_str() {
        "bash" | "shell" if !rest.is_empty() => rest.to_string(),
        t if rest.is_empty() => t.to_string(),
        t => format!("{t} {rest}"),
    }
}

thread_local! {
    /// When each worker on screen was first drawn ready to review, so its mark blinks once, on
    /// the change, and not on every frame after.
    static READY_SINCE: RefCell<HashMap<String, Instant>> = RefCell::new(HashMap::new());
}

/// How long ago each worker in `chips` became ready to review, as first seen at `now`. Workers
/// that are gone or running again are forgotten, so a later change blinks again.
fn ready_for(chips: &[WorkerChip], now: Instant) -> HashMap<String, Duration> {
    READY_SINCE.with(|seen| {
        let mut seen = seen.borrow_mut();
        seen.retain(|id, _| chips.iter().any(|c| &c.id == id && !c.running));
        chips
            .iter()
            .filter(|c| !c.running)
            .map(|c| (c.id.clone(), now.saturating_duration_since(*seen.entry(c.id.clone()).or_insert(now))))
            .collect()
    })
}

/// One worker's row and, while it runs, the step it is on under it:
/// `▶ w1 codex   tests  0:42` then `  └ cargo test importer`. `who_w` and `what_w` line the
/// columns up. A new row inks in; a review mark blinks as it appears (`ready`).
fn worker_rows(wk: &WorkerChip, mark: WorkerMark, cols: (usize, usize), ready: Option<Duration>, w: usize, motion: Motion, lk: &Look) -> Vec<String> {
    let (who_w, what_w) = cols;
    let who = format!("{} {}", wk.id, wk.provider);
    let pad = |s: &str, n: usize| format!("{s}{}", " ".repeat(n.saturating_sub(display_width(s))));
    let body = mark.body_role();
    let who_role = if mark == WorkerMark::Running { Role::Ink } else { body };
    let state = match mark {
        WorkerMark::Running => lk.secondary(&clock(wk.age_ms)),
        WorkerMark::Review => lk.decide("review"),
        WorkerMark::Done => lk.faint("done"),
        WorkerMark::Failed => lk.alert("failed"),
    };
    let calls = if mark == WorkerMark::Running && wk.tools > 0 { format!("  {}", lk.faint(&format!("{} tool calls", wk.tools))) } else { String::new() };
    let shown = ready.is_none_or(|since| motion.blink(since, REVIEW_BLINKS));
    let glyph = if shown { lk.paint(mark.role(), mark.glyph()) } else { " ".to_string() };
    let mut rows = vec![format!("  {glyph} {}  {}  {state}{calls}", lk.paint(who_role, &pad(&who, who_w)), lk.paint(body, &pad(&wk.model, what_w)))];
    if let Some(doing) = wk.activity.as_deref().filter(|_| mark == WorkerMark::Running) {
        rows.push(format!("    {}", lk.faint(&format!("└ {}", step_words(doing)))));
    }
    // A row that just appeared inks in: the whole row steps up to its colours.
    let since = Duration::from_millis(wk.age_ms);
    if motion.ink_in(since, Role::Ink) != Role::Ink {
        let step = motion.ink_in(since, Role::Ink);
        rows = rows.iter().map(|r| lk.paint(step, &strip_ansi(r))).collect();
    }
    rows.into_iter().map(|r| truncate_to_width(&r, w)).collect()
}

/// What the planner's workers are doing, above the box: a section rule,
/// `TEAM ─────────── 1 LIVE · 1 TO REVIEW`, then a row each (`▶ w1 gemini  argon  0:42` with
/// `└ cargo test` under it, `◆ w2 codex  gpt  review` in amber). Nothing when no worker is open.
pub(super) fn workers_rows(app: &App, w: usize, now: Instant, style: Style) -> Vec<String> {
    if app.workers.is_empty() {
        return Vec::new();
    }
    let lk = Look::new(style);
    let motion = Motion::for_style(style);
    let running = app.workers.iter().filter(|x| x.running).count();
    let waiting = app.workers.len() - running;
    let mut counts = Vec::new();
    if running > 0 {
        counts.push(format!("{running} live"));
    }
    if waiting > 0 {
        counts.push(format!("{waiting} to review"));
    }
    let watch = if app.fullscreen { "click an id or /worker to watch" } else { "" };
    let watch_w = if watch.is_empty() { 0 } else { display_width(watch) + 2 };
    let title = section("team", &counts.join(" · "), w.saturating_sub(2 + watch_w).max(1), &lk);
    let watch = if watch.is_empty() { String::new() } else { format!("  {}", lk.faint(watch)) };
    let mut rows = vec![truncate_to_width(&format!("  {title}{watch}"), w)];
    let shown = &app.workers[..app.workers.len().min(WORKER_ROWS)];
    let who_w = shown.iter().map(|c| display_width(&c.id) + 1 + display_width(&c.provider)).max().unwrap_or(0);
    let what_w = shown.iter().map(|c| display_width(&c.model)).max().unwrap_or(0);
    let ready = if motion.is_still() { HashMap::new() } else { ready_for(&app.workers, now) };
    for wk in shown {
        rows.extend(worker_rows(wk, WorkerMark::of(wk), (who_w, what_w), ready.get(&wk.id).copied(), w, motion, &lk));
    }
    if app.workers.len() > WORKER_ROWS {
        rows.push(truncate_to_width(&format!("    {}", lk.faint(&format!("… and {} more", app.workers.len() - WORKER_ROWS))), w));
    }
    rows
}

/// `0:42`, `12:05`: a worker's age.
fn clock(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::ColorDepth;

    fn chip(id: &str, running: bool, age_ms: u64) -> WorkerChip {
        WorkerChip { id: id.into(), provider: "codex".into(), model: "tests".into(), running, age_ms, tools: 0, activity: None }
    }

    fn plain() -> Look {
        Look::with(Style::off(), ColorDepth::TrueColor, false)
    }

    #[test]
    fn every_mark_has_its_glyph_and_its_one_colour() {
        let lk = Look::with(Style::on(), ColorDepth::TrueColor, false);
        let row = |mark| worker_rows(&chip("w1", true, 42_000), mark, (8, 5), None, 80, Motion::STILL, &lk)[0].clone();
        assert_eq!(strip_ansi(&row(WorkerMark::Running)), "  ▶ w1 codex  tests  0:42");
        assert_eq!(strip_ansi(&row(WorkerMark::Review)), "  ◆ w1 codex  tests  review");
        assert_eq!(strip_ansi(&row(WorkerMark::Done)), "  ✓ w1 codex  tests  done");
        assert_eq!(strip_ansi(&row(WorkerMark::Failed)), "  ✗ w1 codex  tests  failed");
        assert!(row(WorkerMark::Review).contains(&lk.decide("◆")), "review is amber");
        assert!(row(WorkerMark::Failed).contains(&lk.alert("✗")), "failed is the alert colour");
        assert!(row(WorkerMark::Done).contains(&lk.faint("✓")), "done is dim");
        assert!(row(WorkerMark::Running).contains(&lk.ink("▶")));
    }

    #[test]
    fn a_running_worker_shows_its_step_faint_under_it() {
        let mut wk = chip("w1", true, 42_000);
        wk.activity = Some("Bash cargo test importer".into());
        let rows = worker_rows(&wk, WorkerMark::Running, (8, 5), None, 80, Motion::STILL, &plain());
        assert_eq!(rows, ["  ▶ w1 codex  tests  0:42", "    └ cargo test importer"]);
        assert_eq!(step_words("Read importer.md"), "read importer.md");
        assert_eq!(step_words("⎿ Bash"), "bash");
        let lk = Look::with(Style::on(), ColorDepth::TrueColor, false);
        assert!(worker_rows(&wk, WorkerMark::Running, (8, 5), None, 80, Motion::STILL, &lk)[1].contains(&lk.faint("└ cargo test importer")));
    }

    #[test]
    fn a_new_row_inks_in_and_a_review_mark_blinks_twice() {
        let lk = Look::with(Style::on(), ColorDepth::TrueColor, false);
        let fresh = worker_rows(&chip("w1", true, 50), WorkerMark::Running, (8, 5), None, 80, Motion::MOVING, &lk);
        assert_eq!(fresh[0], lk.faint("  ▶ w1 codex  tests  0:00"), "50ms in: the whole row is faint");
        let settled = worker_rows(&chip("w1", true, 500), WorkerMark::Running, (8, 5), None, 80, Motion::MOVING, &lk);
        assert!(settled[0].contains(&lk.ink("▶")));
        let blink = |ms: u64| worker_rows(&chip("w2", false, 9000), WorkerMark::Review, (8, 5), Some(Duration::from_millis(ms)), 80, Motion::MOVING, &lk)[0].clone();
        let seen: Vec<bool> = [0, 100, 170, 250, 400].iter().map(|t| strip_ansi(&blink(*t)).contains('◆')).collect();
        assert_eq!(seen, [false, true, false, true, true]);
        let still = worker_rows(&chip("w2", false, 0), WorkerMark::Review, (8, 5), Some(Duration::ZERO), 80, Motion::STILL, &lk);
        assert!(strip_ansi(&still[0]).contains('◆'), "a still screen shows the mark at once");
    }

    #[test]
    fn a_worker_blinks_once_when_it_becomes_ready_not_on_every_frame() {
        let t0 = Instant::now();
        let ready = ready_for(&[chip("w1", false, 0), chip("w2", true, 0)], t0);
        assert_eq!(ready.get("w1"), Some(&Duration::ZERO));
        assert!(!ready.contains_key("w2"));
        let later = ready_for(&[chip("w1", false, 0)], t0 + Duration::from_secs(1));
        assert_eq!(later.get("w1"), Some(&Duration::from_secs(1)));
        ready_for(&[chip("w1", true, 0)], t0 + Duration::from_secs(2));
        let again = ready_for(&[chip("w1", false, 0)], t0 + Duration::from_secs(3));
        assert_eq!(again.get("w1"), Some(&Duration::ZERO), "running again, then ready: it blinks again");
    }
}
