//! The mouse on the full screen: the wheel scrolls, a drag selects and copies, a double-click
//! takes a word, a click opens a link or a worker. Works on the rows drawn last
//! ([`App::screen_rows`]), so what is selected is exactly what is on screen.

use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

use super::*;
use crate::views::screen_selection::{self as sel, Selection};
use jev_orchestration::domain::worker_pilot::PilotMessage;

/// Rows one wheel notch scrolls.
pub const WHEEL_LINES: isize = 4;
/// Two presses on one cell this close together are a double-click.
const DOUBLE_CLICK: Duration = Duration::from_millis(400);

impl App {
    /// New frame geometry invalidates a drag anchored to the old pane boundaries.
    pub fn set_screen_panes(&mut self, panes: &[sel::Pane]) {
        if self.screen_panes != panes {
            self.selection = None;
            self.dragging = false;
        }
        self.screen_panes.clear();
        self.screen_panes.extend_from_slice(panes);
    }

    /// One mouse event at `now`.
    pub fn on_mouse(&mut self, m: MouseEvent, now: Instant) -> Vec<Action> {
        let cell = (usize::from(m.row), usize::from(m.column));
        match m.kind {
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
                let by = if m.kind == MouseEventKind::ScrollUp { WHEEL_LINES } else { -WHEEL_LINES };
                self.selection = None;
                if let Some((view, _)) = self.view.as_mut() {
                    let code = if by > 0 { KeyCode::Up } else { KeyCode::Down };
                    for _ in 0..WHEEL_LINES / 2 {
                        view.0.key(&KeyEvent::new(code, KeyModifiers::NONE));
                    }
                } else if let Some(sheet) = self.sheet.as_mut() {
                    sheet.scroll_by(-by);
                } else if let Some(view) = self.worker_view.as_mut() {
                    view.scroll = if by > 0 { view.scroll.saturating_add(by as usize) } else { view.scroll.saturating_sub(by.unsigned_abs()) };
                } else {
                    self.scroll_chat(by);
                }
                Vec::new()
            }
            MouseEventKind::Down(MouseButton::Left) => {
                let double = self.last_press.is_some_and(|(at, c)| c == cell && now.duration_since(at) <= DOUBLE_CLICK);
                self.last_press = Some((now, cell));
                if double {
                    self.dragging = false;
                    return self.select_word(cell);
                }
                self.selection = Some(Selection::within(sel::pane_at(&self.screen_panes, cell), cell));
                self.dragging = true;
                Vec::new()
            }
            MouseEventKind::Drag(MouseButton::Left) if self.dragging => {
                if let Some(s) = self.selection.as_mut() {
                    s.drag_to(cell);
                }
                Vec::new()
            }
            MouseEventKind::Up(MouseButton::Left) if self.dragging => {
                self.dragging = false;
                let Some(s) = self.selection else { return Vec::new() };
                if s.is_click() {
                    self.selection = None;
                    return self.click(cell);
                }
                self.copy(&s)
            }
            _ => Vec::new(),
        }
    }

    /// A double-click: select the word under it and copy it.
    fn select_word(&mut self, (r, c): (usize, usize)) -> Vec<Action> {
        let Some(row) = self.screen_rows.get(r) else { return Vec::new() };
        let Some((from, to)) = sel::word_at(row, c) else { return Vec::new() };
        let s = Selection { anchor: (r, from), head: (r, to.saturating_sub(1)), pane: sel::pane_at(&self.screen_panes, (r, c)) };
        self.selection = Some(s);
        self.copy(&s)
    }

    /// A click: a worker's id opens its view, a link opens in the browser.
    fn click(&mut self, (r, c): (usize, usize)) -> Vec<Action> {
        let Some(row) = self.screen_rows.get(r) else { return Vec::new() };
        let word = sel::word_text(row, c);
        if let Some(id) = word.and_then(|w| self.workers.iter().find(|x| x.id == w || x.short_id() == w).map(|x| x.id.clone())) {
            self.open_worker(&id);
            return Vec::new();
        }
        sel::url_at(row, c).map(|url| vec![Action::Open(url)]).unwrap_or_default()
    }

    fn copy(&mut self, s: &Selection) -> Vec<Action> {
        let text = sel::selected_text(&self.screen_rows, s);
        if text.is_empty() {
            return Vec::new();
        }
        vec![Action::Copy(text)]
    }

    /// A key while a worker is watched: Esc goes back to the chat, ← and → (on an empty box)
    /// go to the worker before or after it (← from the first goes back to the chat), the other
    /// arrows and pages scroll its steps. `None` lets the key through to the box.
    pub(super) fn worker_view_key(&mut self, k: &KeyEvent) -> Option<Vec<Action>> {
        let page = self.pane_rows.max(2) - 1;
        let at = self.worker_view.as_ref().map(|v| self.workers.iter().position(|w| w.id == v.id))?;
        let switch = self.editor.is_empty() && k.modifiers.is_empty();
        match (k.code, at) {
            (KeyCode::Left, Some(i)) if switch => match i.checked_sub(1) {
                Some(before) => {
                    let id = self.workers[before].id.clone();
                    self.open_worker(&id);
                }
                None => self.worker_view = None,
            },
            (KeyCode::Right, Some(i)) if switch && i + 1 < self.workers.len() => {
                let id = self.workers[i + 1].id.clone();
                self.open_worker(&id);
            }
            _ => {
                let view = self.worker_view.as_mut()?;
                if let (Some(q), KeyCode::Char(c @ ('y' | 'n'))) = (&view.question, k.code) {
                    if switch {
                        let number = q.number;
                        let message = PilotMessage::Answer { question: number, allow: c == 'y' };
                        let worker = view.id.clone();
                        view.question = None;
                        view.answered = Some(number);
                        return Some(vec![Action::Pilot { worker, message }]);
                    }
                }
                match k.code {
                    KeyCode::Esc => self.worker_view = None,
                    KeyCode::Up => view.scroll += 1,
                    KeyCode::Down => view.scroll = view.scroll.saturating_sub(1),
                    KeyCode::PageUp => view.scroll += page,
                    KeyCode::PageDown => view.scroll = view.scroll.saturating_sub(page),
                    KeyCode::End => view.scroll = 0,
                    _ => return None,
                }
            }
        }
        Some(Vec::new())
    }

    /// `/worker [id]` on the full screen: watch that worker, or the newest running one (else
    /// the newest). The text is the whole line typed; `None` when it is not this command.
    pub(super) fn worker_command(&mut self, line: &str) -> Option<Vec<Action>> {
        let mut words = line.split_whitespace();
        if words.next() != Some("/worker") || !self.fullscreen {
            return None;
        }
        let wanted = words.next();
        let id = match wanted {
            Some(w) => self.workers.iter().find(|x| x.id == w || x.short_id() == w || x.id.ends_with(&format!("-{w}"))).map(|x| x.id.clone()).or_else(|| Some(w.to_string())),
            None => self.workers.iter().rev().find(|x| x.running).or_else(|| self.workers.last()).map(|x| x.id.clone()),
        };
        match id {
            Some(id) => self.open_worker(&id),
            None => self.notice = Some(("no worker to watch: none is open in this project".to_string(), Instant::now())),
        }
        Some(Vec::new())
    }

    /// What the person types in a worker's view goes to that worker: a message, or `/stop` and
    /// `/restart`. Other commands run as anywhere; `None` when this is not for the worker.
    pub(super) fn pilot_command(&mut self, text: &str) -> Option<Vec<Action>> {
        let view = self.worker_view.as_ref()?;
        let message = match text {
            "/stop" => PilotMessage::Stop,
            "/restart" => PilotMessage::Restart,
            t if t.starts_with('/') => return None,
            t => PilotMessage::Say(t.to_string()),
        };
        let short = short_worker_id(&view.id);
        if !self.workers.iter().any(|w| w.id == view.id && w.running) {
            if let PilotMessage::Say(t) = &message {
                self.editor.set(t);
            }
            self.notice = Some((format!("{short} is not running, so nothing can reach it"), Instant::now()));
            return Some(Vec::new());
        }
        let said = match &message {
            PilotMessage::Stop => format!("stopping {short}: its work will not be kept"),
            PilotMessage::Restart => format!("restarting {short} from its brief; its changes stay"),
            _ => format!("sent to {short}"),
        };
        self.notice = Some((said, Instant::now()));
        Some(vec![Action::Pilot { worker: view.id.clone(), message }])
    }

    /// Watch worker `id` in the chat pane's place.
    pub fn open_worker(&mut self, id: &str) {
        self.selection = None;
        self.worker_view = Some(WorkerView { id: id.to_string(), steps: Vec::new(), scroll: 0, question: None, answered: None });
    }
}
