use super::*;
use crate::app::screen_state::mouse::WHEEL_LINES;
use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

fn mouse(kind: MouseEventKind, row: u16, column: u16) -> MouseEvent {
    MouseEvent { kind, column, row, modifiers: KeyModifiers::NONE }
}

fn screen(a: &mut App) {
    a.fullscreen = true;
    a.screen_rows = vec!["  first line of text".into(), "  see https://example.com/x now".into(), "  ▶ w7-1  codex · gpt   running".into()];
    a.workers = vec![WorkerChip { id: "w7-1".into(), provider: "codex".into(), model: "gpt".into(), running: true, age_ms: 0, tools: 0, activity: None }];
}

#[test]
fn a_drag_selects_and_copies_and_a_key_clears_it() {
    let mut a = app();
    screen(&mut a);
    let now = Instant::now();
    assert!(a.on_mouse(mouse(MouseEventKind::Down(MouseButton::Left), 0, 2), now).is_empty());
    a.on_mouse(mouse(MouseEventKind::Drag(MouseButton::Left), 0, 6), now);
    assert!(a.selection.is_some());
    let out = a.on_mouse(mouse(MouseEventKind::Up(MouseButton::Left), 0, 6), now);
    assert!(matches!(out.as_slice(), [Action::Copy(t)] if t == "first"), "{out:?}");
    assert!(a.selection.is_some(), "the highlight stays after copying");
    a.on_key(key(KeyCode::Char('x')), now);
    assert!(a.selection.is_none());
}

#[test]
fn a_double_click_copies_the_word() {
    let mut a = app();
    screen(&mut a);
    let now = Instant::now();
    for _ in 0..2 {
        a.on_mouse(mouse(MouseEventKind::Down(MouseButton::Left), 0, 9), now);
    }
    let out = a.on_mouse(mouse(MouseEventKind::Up(MouseButton::Left), 0, 9), now);
    assert!(out.is_empty(), "already copied on the press");
    assert_eq!(a.selection.map(|s| s.ordered()), Some(((0, 8), (0, 11))));
}

#[test]
fn a_click_opens_a_link_or_a_worker() {
    let mut a = app();
    screen(&mut a);
    let t0 = Instant::now();
    a.on_mouse(mouse(MouseEventKind::Down(MouseButton::Left), 1, 12), t0);
    let out = a.on_mouse(mouse(MouseEventKind::Up(MouseButton::Left), 1, 12), t0);
    assert!(matches!(out.as_slice(), [Action::Open(u)] if u == "https://example.com/x"), "{out:?}");
    let t1 = t0 + Duration::from_secs(1);
    a.on_mouse(mouse(MouseEventKind::Down(MouseButton::Left), 2, 6), t1);
    a.on_mouse(mouse(MouseEventKind::Up(MouseButton::Left), 2, 6), t1);
    assert_eq!(a.worker_view.as_ref().map(|v| v.id.as_str()), Some("w7-1"));
    a.on_key(key(KeyCode::Esc), t1);
    assert!(a.worker_view.is_none(), "Esc goes back to the chat");
}

#[test]
fn slash_worker_watches_the_newest_running_worker() {
    let mut a = app();
    screen(&mut a);
    typed(&mut a, "/worker");
    let out = a.on_key(key(KeyCode::Enter), Instant::now());
    assert!(out.is_empty(), "{out:?}");
    assert_eq!(a.worker_view.as_ref().map(|v| v.id.as_str()), Some("w7-1"));
    a.worker_view = None;
    a.workers.clear();
    typed(&mut a, "/worker");
    a.on_key(key(KeyCode::Enter), Instant::now());
    assert!(a.worker_view.is_none() && a.notice.is_some());
}

#[test]
fn the_wheel_scrolls_the_worker_view_when_it_is_open() {
    let mut a = app();
    screen(&mut a);
    a.open_worker("w7-1");
    a.on_mouse(mouse(MouseEventKind::ScrollUp, 0, 0), Instant::now());
    assert_eq!(a.worker_view.as_ref().map(|v| v.scroll), Some(WHEEL_LINES as usize));
    assert_eq!(a.scroll_pending, 0);
}
