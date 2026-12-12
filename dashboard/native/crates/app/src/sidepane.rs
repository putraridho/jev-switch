//! The side pane in the shell: Mod \ shows it in the rail's place beside Chat's conversation (a
//! full sheet when the window is narrow) on the tab last shown, and moves the keyboard there;
//! Mod \ again hides it. Mod Alt P and Mod Alt E open it on Preview or Files. One pane per
//! working folder, so a session's page and open files outlive switching away.

use std::sync::Arc;

use flashboard_chat::interface::screen::RailSlot;
use gpui::{AppContext as _, Context, Entity, Global, Window};
use sidepane::application::ports::{Browser, Folder};
use sidepane::domain::address::normalise;
use sidepane::domain::pane::{open_tab, toggle, Tab, Toggle};
use sidepane::domain::preview::Preview;
use sidepane::infrastructure::chromium::ChromeBrowser;
use sidepane::infrastructure::disk::DiskFolder;
use sidepane::infrastructure::fixture::{self, SampleBrowser, SampleFolder};
use sidepane::interface::pane::{Pane, PaneEvent};

use crate::nav::{Page, Section};
use crate::shell::Shell;

/// Where the pane's page and folder come from: the design's samples, or the real browser and disk.
#[derive(Clone)]
pub struct Sources {
    /// What draws the page.
    pub browser: Arc<dyn Browser>,
    /// Whether the folder is the design's (in memory) rather than the disk.
    pub sample: bool,
}

impl Global for Sources {}

impl Sources {
    /// The design's page and folder.
    pub fn sample() -> Self {
        Self { browser: Arc::new(SampleBrowser(pictures())), sample: true }
    }

    /// The design's folder with the installed browser (`--pane live:<address>`).
    pub fn sample_folder_live_page() -> Self {
        Self { browser: Arc::new(ChromeBrowser), sample: true }
    }

    /// The disk, and the Chrome, Chromium or Edge installed here (without one, the pane says so).
    pub fn live() -> Self {
        Self { browser: Arc::new(ChromeBrowser), sample: false }
    }
}

/// The sample page's pictures: the ones Chat's media samples carry.
fn pictures() -> fixture::Pictures {
    use flashboard_chat::infrastructure::media_sample::bytes;
    fixture::Pictures { light: bytes("appearance-light.png").unwrap_or_default(), dark: bytes("appearance-dark.png").unwrap_or_default() }
}

/// A design frame of the side pane (`--pane`), opened with the first window.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Frame {
    /// V1: Claude is checking the page.
    Preview,
    /// V2: you took over the page.
    TakeOver,
    /// F1: Appearance.svelte open, a line unsaved, two lines selected.
    Files,
    /// F2: Claude is writing the file; its tab is read-only.
    Locked,
    /// F2: Claude wrote the file over your unsaved line.
    Conflict,
    /// `live:<address>`: the Preview tab drawing `address` with the installed browser, its log
    /// empty (to try the real browser against the sample folder).
    Live(String),
}

impl Frame {
    /// The frame a `--pane` value names.
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "preview" => Self::Preview,
            "take-over" => Self::TakeOver,
            "files" => Self::Files,
            "locked" => Self::Locked,
            "conflict" => Self::Conflict,
            live if live.starts_with("live:") => Self::Live(normalise(&live["live:".len()..])),
            _ => return None,
        })
    }
}

impl Global for Frame {}

impl Shell {
    /// The pane for the folder Chat's session works in, made on first use.
    fn pane_for_chat(&mut self, page: Option<Preview>, window: &mut Window, cx: &mut Context<Self>) -> Entity<Pane> {
        let (folder, _, _) = self.chat.read(cx).session_folder(cx);
        if let Some((_, pane)) = self.panes.iter().find(|(at, _)| *at == folder) {
            return pane.clone();
        }
        let sources = cx.try_global::<Sources>().cloned().unwrap_or_else(Sources::live);
        let files: Arc<dyn Folder> = if sources.sample {
            Arc::new(SampleFolder::default())
        } else {
            // A worktree's `.git` is a file pointing at the main repository.
            let worktree = folder.join(".git").is_file();
            Arc::new(DiskFolder::new(folder.clone(), worktree, Arc::new(changes::infrastructure::git_cli::GitCli)))
        };
        let mode = self.mode;
        let page = page.unwrap_or_default();
        let pane = cx.new(|cx| Pane::new(Arc::clone(&sources.browser), page, files, mode, window, cx));
        let root = folder.clone();
        cx.subscribe_in(&pane, window, move |shell, _, event: &PaneEvent, window, cx| match event {
            PaneEvent::Hide => shell.hide_pane(window, cx),
            PaneEvent::AddToMessage(mention) => shell.chat.update(cx, |chat, cx| chat.mention_in_message(mention, window, cx)),
            PaneEvent::Resized(width) => shell.chat.update(cx, |chat, cx| chat.set_pane_width(*width, cx)),
            PaneEvent::Start(command) => shell.start_dev_command(command, window, cx),
            PaneEvent::OpenDefault(path) => cx.open_with_system(&root.join(path)),
        })
        .detach();
        let saver = pane.downgrade();
        let width = pane.read(cx).width();
        self.chat.update(cx, |chat, cx| {
            chat.set_pane_width(width, cx);
            chat.save_before_send(folder.clone(), move |cx| {
                let _ = saver.update(cx, |pane, cx| pane.save_all(cx));
            });
        });
        self.panes.push((folder, pane.clone()));
        pane
    }

    /// Puts the pane in the rail's place on `tab` with the keyboard in it.
    fn show_pane(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        if self.section != Section::Chat {
            self.open(Page::Chat, window, cx);
        }
        let pane = self.pane_for_chat(None, window, cx);
        self.chat.update(cx, |chat, cx| chat.fill_rail(RailSlot::Pane(pane.clone().into()), cx));
        pane.update(cx, |pane, cx| pane.show(tab, window, cx));
    }

    /// Mod \: show the pane on its last tab; when it has the keyboard, hide it.
    pub(crate) fn toggle_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let open = self.chat.read(cx).has_pane();
        let pane = self.pane_for_chat(None, window, cx);
        let (focused, last) = (pane.read(cx).has_focus(window, cx), pane.read(cx).tab());
        self.apply_pane(toggle(open, focused, last), window, cx);
    }

    /// Mod Alt P, Mod Alt E: the pane on that tab.
    pub(crate) fn open_pane(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        self.apply_pane(open_tab(tab), window, cx);
    }

    fn apply_pane(&mut self, toggle: Toggle, window: &mut Window, cx: &mut Context<Self>) {
        match toggle {
            Toggle::Show(tab) => self.show_pane(tab, window, cx),
            Toggle::Hide => self.hide_pane(window, cx),
        }
    }

    /// Hides the pane: the rail comes back, and Chat has the keyboard. The page and files stay.
    pub(crate) fn hide_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use gpui::Focusable as _;
        if self.chat.read(cx).has_pane() {
            self.chat.update(cx, |chat, cx| chat.fill_rail(RailSlot::Usage, cx));
        }
        self.sync_panes(window, cx);
        window.focus(&self.chat.focus_handle(cx), cx);
    }

    /// Keeps the side pane synced to the active session's folder: pauses panes not on screen,
    /// and swaps to the new session folder's pane when the pane is open and the folder changed.
    pub(crate) fn sync_panes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.chat.read(cx).has_pane().then(|| self.chat.read(cx).session_folder(cx).0);
        let mut previous_tab = None;
        for (folder, pane) in self.panes.clone() {
            let on = shown.as_ref() == Some(&folder);
            if !on && pane.read(cx).is_shown() {
                previous_tab = Some(pane.read(cx).tab());
                pane.update(cx, |pane, cx| pane.set_shown(false, window, cx));
            }
        }
        if let Some(folder) = shown {
            let active_shown = self.panes.iter().any(|(at, pane)| *at == folder && pane.read(cx).is_shown());
            if !active_shown {
                let pane = self.pane_for_chat(None, window, cx);
                self.chat.update(cx, |chat, cx| chat.fill_rail(RailSlot::Pane(pane.clone().into()), cx));
                pane.update(cx, |pane, cx| {
                    if let Some(tab) = previous_tab {
                        pane.set_tab(tab, window, cx);
                    }
                    pane.set_shown(true, window, cx);
                });
            }
        }
    }

    /// "Start pnpm dev": the dev command in a terminal tab of this session, the terminal shown.
    fn start_dev_command(&mut self, command: &str, window: &mut Window, cx: &mut Context<Self>) {
        let dock = self.dock_for_chat(window, cx);
        let (program, flag) = if cfg!(windows) { ("cmd", "/C") } else { ("sh", "-c") };
        dock.update(cx, |dock, cx| dock.open_command(program, &[flag, command], None, cx));
        self.chat.update(cx, |chat, cx| chat.set_dock(Some(dock.clone().into()), cx));
    }

    /// Opens what a design frame asked for (`--pane`).
    pub(crate) fn open_pane_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(frame) = cx.try_global::<Frame>().cloned() else { return };
        if self.section != Section::Chat {
            self.open(Page::Chat, window, cx);
        }
        let page = match &frame {
            Frame::TakeOver => fixture::taken_over(),
            Frame::Live(address) => Preview::at(address),
            _ => fixture::checking(),
        };
        let pane = self.pane_for_chat(Some(page), window, cx);
        self.chat.update(cx, |chat, cx| chat.fill_rail(RailSlot::Pane(pane.clone().into()), cx));
        let tab = if matches!(frame, Frame::Preview | Frame::TakeOver | Frame::Live(_)) { Tab::Preview } else { Tab::Files };
        pane.update(cx, |pane, cx| {
            pane.show(tab, window, cx);
            if !matches!(frame, Frame::Live(_)) {
                pane.preview().update(cx, |preview, cx| preview.set_shots(&fixture::shots(pictures()), cx));
            }
            if tab == Tab::Preview {
                return;
            }
            let files = pane.files().clone();
            files.update(cx, |files, cx| {
                files.open_now(fixture::APPEARANCE_PATH, window, cx);
                files.open_now(fixture::STORE_PATH, window, cx);
                let editor = files.editor().clone();
                editor.update(cx, |editor, cx| {
                    editor.show(0, window, cx);
                    match frame {
                        Frame::Files => {
                            editor.type_line(fixture::YOUR_LINE.0, fixture::YOUR_LINE.1, window, cx);
                            editor.select_lines(13, 14, window, cx);
                        }
                        Frame::Locked => editor.claude_writing(fixture::APPEARANCE_PATH, true, window, cx),
                        Frame::Conflict => {
                            editor.type_line(fixture::YOUR_LINE.0, fixture::YOUR_LINE.1, window, cx);
                            editor.disk_changed(fixture::APPEARANCE_PATH, &fixture::claudes_rewrite(), window, cx);
                        }
                        Frame::Preview | Frame::TakeOver | Frame::Live(_) => {}
                    }
                });
            });
        });
    }
}
