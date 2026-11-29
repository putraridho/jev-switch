use super::*;

#[test]
fn open_workers_are_listed_above_the_box_with_who_and_how_long() {
    use crate::app::screen_state::WorkerChip;
    let mut a = app();
    let chip = |id: &str, running: bool, age_ms: u64| WorkerChip { id: id.into(), provider: "gemini".into(), model: "argon".into(), running, age_ms, tools: 0, activity: None };
    a.workers = vec![chip("w1", true, 42_000), chip("w2", false, 90_000)];
    let text = screen(&a, 80);
    assert!(text.contains("\n  TEAM ─") && text.contains("─ 1 LIVE · 1 TO REVIEW\n"), "{text}");
    assert!(text.contains("\n  ▶ w1 gemini  argon  0:42\n"), "{text}");
    assert!(text.contains("\n  ◆ w2 gemini  argon  review\n"), "{text}");
    a.workers[0].tools = 7;
    a.workers[0].activity = Some("Bash cargo test".into());
    let text = screen(&a, 80);
    assert!(text.contains("argon  0:42  7 tool calls"), "{text}");
    assert!(text.contains("\n    └ cargo test\n"), "the step, faint under the worker: {text}");
    a.workers = (0..6).map(|i| chip(&format!("w{i}"), true, 1000)).collect();
    assert!(screen(&a, 80).contains("… and 2 more"));
    assert!(!screen(&app(), 80).contains("TEAM"));
    let on = render(&a, 80, Instant::now(), ON).rows.join("\n");
    assert!(strip_ansi(&on).contains("TEAM") && on.contains('\x1b'));
}

#[test]
fn a_running_turn_shows_the_working_row_the_queue_and_the_keys_for_now() {
    let mut a = app();
    a.on_front(FrontMsg::TurnStarted);
    a.on_front(FrontMsg::Label("claude · sonnet-5-5".into()));
    a.on_front(FrontMsg::Activity("Bash cargo test".into()));
    a.queue.push_back("then run clippy".into());
    let s = screen(&a, 80);
    let work = s.lines().nth(1).unwrap_or_default();
    assert!(work.starts_with("  ● running cargo test  ●●●●●  0s") && work.ends_with("claude · sonnet-5-5   [esc] stop"), "a still meter without colour: {work}");
    assert!(s.contains("\n  #1 then run clippy\n"), "{s}");
    assert!(s.contains("› type to queue a message for after this turn"), "{s}");
    assert!(s.lines().last().is_some_and(|l| l.starts_with("EDIT   auto · claude · sonnet-5-5") && l.ends_with("[⏎] queue   [⇧⇥] mode")), "Esc is said once, on the working row: {s}");
    assert_eq!(s.matches("esc").count(), 1, "{s}");
    let on = render(&a, 80, Instant::now(), ON).rows[1].clone();
    let lk = crate::render::look::Look::new(ON);
    assert!(on.contains(&lk.ink("running")) && on.contains(&lk.secondary("cargo test")), "the verb in ink, what it acts on secondary: {on:?}");
    assert!(on.contains(&lk.keycap("esc")) && strip_ansi(&on).contains(" esc  stop"), "the stop hint is a keycap: {on:?}");
}

#[test]
fn the_working_row_says_what_is_happening_as_an_action() {
    assert_eq!(doing(None), "Thinking");
    assert_eq!(doing(Some("Bash cargo test")), "Running cargo test");
    assert_eq!(doing(Some("Read src/a.rs")), "Reading src/a.rs");
    assert_eq!(doing(Some("Grep TODO")), "Searching TODO");
    assert_eq!(doing(Some("delegate write the tests")), "Delegating write the tests");
    assert_eq!(doing(Some("mcp__jev__delegate parser")), "Delegating parser");
    assert_eq!(doing(Some("spawn_agent search")), "Delegating search");
    assert_eq!(doing(Some("stopping...")), "stopping...");
}

#[test]
fn an_approval_replaces_the_box_with_a_raised_card_of_numbered_choices() {
    let mut a = app();
    let (reply, _rx) = tokio::sync::oneshot::channel();
    a.on_front(FrontMsg::Approval(Box::new(ApprovalAsk {
        tool: "Bash".into(),
        notes: vec!["runs in the background".into()],
        lines: vec!["cargo test --quiet".into()],
        always: Some("Bash(cargo test:*)".into()),
        note: None,
        reply,
    })));
    let f = render(&a, 70, Instant::now(), OFF);
    let s = f.rows.join("\n");
    assert!(f.rows[1].starts_with("▌ Allow Bash?"), "{s}");
    assert!(s.contains("▌ cargo test --quiet"), "{s}");
    assert!(s.contains("▌ ● 1. Yes "), "{s}");
    assert!(s.contains("▌ ○ 2. Yes, and don't ask again (Bash(cargo test:*))"), "{s}");
    assert!(s.contains("▌ ○ 3. No, and tell the model what to do instead"), "{s}");
    assert!(f.rows.last().is_some_and(|r| r.starts_with("[1–3] choose   [↑↓] move   [⏎] confirm   [esc] no")), "{s}");
    assert!(!s.contains("› "), "no input line while the card is up: {s}");
    assert_eq!(f.cursor, None, "no text cursor on a card");
    let on = render(&a, 70, Instant::now(), ON);
    assert!(on.rows[1..7].iter().all(|r| r.contains("\x1b[48;5;236")), "the card is one raised surface: {:?}", on.rows);
}

#[test]
fn every_row_fits_one_column_short_of_the_terminal_at_every_width_and_style() {
    let mut a = app();
    typed(&mut a, "/");
    a.on_front(FrontMsg::TurnStarted);
    a.queue.push_back("日本語のメッセージ ".repeat(10));
    a.git = Some("main ±3".into());
    a.context = Some(91);
    for width in [1, 10, 20, 21, 40, 79, 80, 200] {
        for style in [ON, OFF] {
            let f = render(&a, width, Instant::now(), style);
            for row in &f.rows {
                assert!(display_width(row) < width.max(21), "{:?} at {width}", strip_ansi(row));
                assert!(!row.contains('\n'));
            }
            if !style.enabled {
                assert!(f.rows.iter().all(|r| !r.contains('\x1b')));
            }
        }
    }
}

#[test]
fn elicitation_shows_a_safe_form_and_preserves_terminal_width() {
    use jev_backend::{ElicitationRequest, ElicitationKind, ElicitationField, FieldKind};
    let mut a = app();
    let (reply, _) = tokio::sync::oneshot::channel();
    a.on_front(crate::console::front::FrontMsg::Elicitation {
        request: ElicitationRequest { id: "e".into(), server: "lunagraph".into(), message: "Run pnpm install?\n\x1b[2J".into(), kind: ElicitationKind::Form(vec![ElicitationField {
            name: "approve".into(), title: "Approve".into(), description: "Let the agent do this".into(), required: true, kind: FieldKind::Boolean, default: "false".into(), min: None, max: None, min_length: None, max_length: None,
        }]) }, reply,
    });
    for width in [30, 80] {
        let frame = render(&a, width, Instant::now(), OFF);
        let text = frame.rows.join("\n");
        assert!(text.contains("Run pnpm install?"));
        assert!(text.contains("false"));
        assert!(text.contains("␛[2J"));
        assert!(!text.contains('\x1b'));
        assert!(frame.rows.iter().all(|r| display_width(r) < width));
        let (row, col) = frame.cursor.unwrap();
        assert!(row < frame.rows.len() && col < width);
    }
}
