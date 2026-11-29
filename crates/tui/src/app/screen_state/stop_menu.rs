//! The STOP menu Esc opens while a team works: stop everything, or keep going. Esc again,
//! or Ctrl-C, stops everything.

use super::*;
use crate::input::list_cursor::ListCursor;
use crate::views::agent_orch::stop::{CHOICES, STOP};

impl App {
    /// Stop the running turn now; what was typed goes first, right after the stop.
    pub(super) fn stop_now(&mut self) -> Vec<Action> {
        self.stop_menu = None;
        let text = self.editor.take();
        if !text.trim().is_empty() {
            self.history.remember(&text);
            self.queue.push_front(text);
        }
        self.edited();
        vec![Action::Stop]
    }

    /// A key while the STOP menu is open: `None` when it is closed.
    pub(super) fn stop_menu_key(&mut self, k: &KeyEvent) -> Option<Vec<Action>> {
        let selected = self.stop_menu?;
        let mut cursor = ListCursor::at(selected);
        if cursor.key(k, CHOICES.len(), CHOICES.len()) {
            self.stop_menu = Some(cursor.selected);
            return Some(Vec::new());
        }
        match k.code {
            KeyCode::Esc => return Some(self.stop_now()),
            KeyCode::Char('c') if ctrl(k) => return Some(self.stop_now()),
            KeyCode::Enter if selected == STOP => return Some(self.stop_now()),
            KeyCode::Enter => self.stop_menu = None,
            _ => {}
        }
        Some(Vec::new())
    }
}
