//! The terminal panel in the shell: Ctrl ` shows it under Chat's conversation (a sheet when
//! the window is narrow) and moves the keyboard there; Ctrl ` again hides it and gives Chat the
//! keyboard back. One panel per working folder, so a session's tabs outlive switching away.

use std::sync::Arc;

use gpui::{AppContext as _, Context, Entity, Global, Window};
use terminal::application::ports::Spawner;
use terminal::infrastructure::pty::PtySpawner;
use terminal::interface::dock::{Dock, DockEvent};

use crate::nav::{Page, Section};
use crate::shell::Shell;

/// What starts the shells: the real pseudo-terminal, or the design's sample screens.
#[derive(Clone)]
pub struct Spawning(pub Arc<dyn Spawner>);

impl Global for Spawning {}

/// A design frame of the terminal (`--terminal`), opened with the first window.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Frame {
    /// T1 and T2: three tabs, the failing test run, some output selected.
    Open,
}

impl Global for Frame {}

impl Shell {
    /// The panel for the folder Chat's session works in, made on first use.
    pub(crate) fn dock_for_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<Dock> {
        let (folder, shown, branch) = self.chat.read(cx).session_folder(cx);
        if let Some(dock) = self.docks.iter().find(|dock| dock.read(cx).folder() == folder) {
            return dock.clone();
        }
        let spawner = cx.try_global::<Spawning>().map_or_else(|| Arc::new(PtySpawner) as Arc<dyn Spawner>, |s| Arc::clone(&s.0));
        let mode = self.mode;
        let dock = cx.new(|cx| Dock::new(spawner, folder, shown, branch, None, mode, cx));
        cx.subscribe_in(&dock, window, |shell, _, event: &DockEvent, window, cx| match event {
            DockEvent::Hide => shell.hide_terminal(window, cx),
            DockEvent::AddToMessage(text) => {
                shell.chat.update(cx, |chat, cx| chat.append_to_message(text, window, cx));
            }
        })
        .detach();
        self.docks.push(dock.clone());
        dock
    }

    /// Ctrl `: show the panel and move the keyboard into it; when it has the keyboard, hide it.
    pub(crate) fn toggle_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use gpui::Focusable as _;
        if self.section != Section::Chat {
            self.open(Page::Chat, window, cx);
        }
        let dock = self.dock_for_chat(window, cx);
        let shown = self.chat.read(cx).has_dock();
        if shown && !dock.focus_handle(cx).contains_focused(window, cx) {
            window.focus(&dock.focus_handle(cx), cx);
            return;
        }
        if shown {
            self.hide_terminal(window, cx);
            return;
        }
        if !dock.read(cx).has_tabs() {
            dock.update(cx, |dock, cx| dock.open_tab(cx));
        }
        self.chat.update(cx, |chat, cx| chat.set_dock(Some(dock.clone().into()), cx));
        window.focus(&dock.focus_handle(cx), cx);
    }

    /// Ctrl Shift `: a new tab, with the panel shown.
    pub(crate) fn new_terminal_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.chat.read(cx).has_dock() {
            self.toggle_terminal(window, cx);
        }
        let dock = self.dock_for_chat(window, cx);
        dock.update(cx, |dock, cx| dock.open_tab(cx));
    }

    /// Hides the panel; its tabs keep running, and Chat has the keyboard.
    pub(crate) fn hide_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use gpui::Focusable as _;
        self.chat.update(cx, |chat, cx| chat.set_dock(None, cx));
        window.focus(&self.chat.focus_handle(cx), cx);
    }

    /// Opens what a design frame asked for (`--terminal`).
    pub(crate) fn open_terminal_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use gpui::Focusable as _;
        let Some(Frame::Open) = cx.try_global::<Frame>().copied() else { return };
        let dock = self.dock_for_chat(window, cx);
        dock.update(cx, |dock, cx| {
            dock.open_command("zsh", &[], None, cx);
            dock.open_command("pnpm", &["dev"], None, cx);
            dock.open_command("cargo", &["watch"], Some("Claude"), cx);
            dock.mark_failed(0, cx);
            dock.show_tab(0, cx);
            dock.select_rows(5, 6, cx);
        });
        self.chat.update(cx, |chat, cx| chat.set_dock(Some(dock.clone().into()), cx));
        window.focus(&dock.focus_handle(cx), cx);
    }
}
