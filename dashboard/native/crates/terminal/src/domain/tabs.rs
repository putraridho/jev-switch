//! The terminals of a session: tabs, which one is on show, and how each stands.

/// A tab's identity, which outlives its position.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct TabId(pub u32);

/// How a tab's process stands.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Life {
    /// Running.
    Running,
    /// Ended with this exit code.
    Ended(i32),
}

/// One terminal.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Tab {
    /// Its identity.
    pub id: TabId,
    /// What it is called: the program ("zsh") or the command ("pnpm dev").
    pub name: String,
    /// Who started it, when it was not the person ("Claude").
    pub started_by: Option<String>,
    /// How it stands.
    pub life: Life,
    /// The last exit was not zero.
    pub failed: bool,
}

impl Tab {
    /// A running tab called `name`.
    pub fn new(id: TabId, name: impl Into<String>) -> Self {
        Self { id, name: name.into(), started_by: None, life: Life::Running, failed: false }
    }

    /// The process ended with `code`: the tab keeps its output and marks a failure.
    pub fn end(&mut self, code: i32) {
        self.life = Life::Ended(code);
        self.failed = code != 0;
    }
}

/// The tabs of one session's terminal panel.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Tabs {
    items: Vec<Tab>,
    active: usize,
    next: u32,
}

impl Tabs {
    /// A new tab called `name`, which becomes the one on show.
    pub fn open(&mut self, name: impl Into<String>) -> TabId {
        let id = TabId(self.next);
        self.next += 1;
        self.items.push(Tab::new(id, name));
        self.active = self.items.len() - 1;
        id
    }

    /// The tabs in order.
    pub fn all(&self) -> &[Tab] {
        &self.items
    }

    /// The tab on show.
    pub fn current(&self) -> Option<&Tab> {
        self.items.get(self.active)
    }

    /// Where the tab on show is.
    pub fn position(&self) -> usize {
        self.active
    }

    /// Shows `id`.
    pub fn show(&mut self, id: TabId) {
        if let Some(at) = self.items.iter().position(|tab| tab.id == id) {
            self.active = at;
        }
    }

    /// Shows the next tab (or the previous), wrapping around.
    pub fn step(&mut self, forward: bool) {
        let n = self.items.len();
        if n > 1 {
            self.active = if forward { (self.active + 1) % n } else { (self.active + n - 1) % n };
        }
    }

    /// The tab `id`, to change how it stands.
    pub fn get_mut(&mut self, id: TabId) -> Option<&mut Tab> {
        self.items.iter_mut().find(|tab| tab.id == id)
    }

    /// Closes `id`; the tab before it (or the first) is shown after.
    pub fn close(&mut self, id: TabId) {
        let Some(at) = self.items.iter().position(|tab| tab.id == id) else { return };
        self.items.remove(at);
        if self.active > at || self.active >= self.items.len() {
            self.active = self.active.saturating_sub(1).min(self.items.len().saturating_sub(1));
        }
    }

    /// No tab is open.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_tab_is_shown_and_the_tabs_wrap() {
        let mut tabs = Tabs::default();
        let (a, b, c) = (tabs.open("zsh"), tabs.open("pnpm dev"), tabs.open("cargo watch"));
        assert_eq!(tabs.current().map(|t| t.id), Some(c));
        tabs.step(true);
        assert_eq!(tabs.current().map(|t| t.id), Some(a));
        tabs.step(false);
        assert_eq!(tabs.current().map(|t| t.id), Some(c));
        tabs.show(b);
        assert_eq!(tabs.position(), 1);
    }

    #[test]
    fn closing_keeps_a_tab_on_show() {
        let mut tabs = Tabs::default();
        let (a, b, c) = (tabs.open("a"), tabs.open("b"), tabs.open("c"));
        tabs.close(c);
        assert_eq!(tabs.current().map(|t| t.id), Some(b));
        tabs.close(a);
        assert_eq!(tabs.current().map(|t| t.id), Some(b));
        tabs.close(b);
        assert!(tabs.is_empty() && tabs.current().is_none());
    }

    #[test]
    fn a_failed_exit_marks_the_tab() {
        let mut tab = Tab::new(TabId(0), "zsh");
        tab.end(0);
        assert!(!tab.failed);
        tab.end(2);
        assert!(tab.failed);
        assert_eq!(tab.life, Life::Ended(2));
    }
}
