//! The window's root view: the side panel, then the page on screen beside it.

use changes::interface::sheet::{ChangesSheet, OpenChanges, SheetEvent};
use flashboard_agents::application::monitor::Screen;
use flashboard_agents::interface::screen::{AgentsScreen, NextWaiting, StartSession};
use flashboard_chat::interface::screen::ChatScreen;
use flashboard_schedule::interface::entry::OpenScheduled;
use flashboard_schedule::interface::page::{PageEvent, ScheduledPage};
use flashboard_settings::interface::screen::{SettingsEvent, SettingsScreen};
use flashboard_usage::interface::page::{UsageEvent, UsagePage};
use gpui::{div, prelude::*, Context, Entity, FocusHandle, Focusable, Window};
use waffle::px;
use waffle::{root_font, Mode, Waffle};

use crate::nav::{Page, Section, Sidebar};

/// The root view.
pub struct Shell {
    pub(crate) section: Section,
    pub(crate) agents: Entity<AgentsScreen>,
    pub(crate) usage: Entity<UsagePage>,
    pub(crate) settings: Entity<SettingsScreen>,
    pub(crate) chat: Entity<ChatScreen>,
    pub(crate) mode: Option<Mode>,
    pub(crate) focus: FocusHandle,
    /// The palette and cheatsheet over the page, and the pages visited (`keymap.rs`).
    pub(crate) layers: crate::keymap::Layers,
    /// The Changes sheet over the page, while it is open.
    pub(crate) changes: Option<Entity<ChangesSheet>>,
    /// The toasts over the page (zoom, the first-launch keys).
    pub(crate) toasts: Entity<waffle::toast::Toasts>,
    /// The terminal panels, one per working folder, while the app runs (`terminal.rs`).
    pub(crate) docks: Vec<Entity<::terminal::interface::dock::Dock>>,
    /// The side panes, one per working folder, while the app runs (`sidepane.rs`).
    pub(crate) panes: Vec<(std::path::PathBuf, Entity<::sidepane::interface::pane::Pane>)>,
    /// Chat's Scheduled page, shown in place of the conversation.
    pub(crate) scheduled: Entity<ScheduledPage>,
    /// Whether the side panel is folded, and its drawer open (`sidebar.rs`).
    pub(crate) sidebar: Sidebar,
}

/// The screens the shell holds: the agents monitor, Usage, Settings and Chat.
pub type Screens = (Entity<AgentsScreen>, Entity<UsagePage>, Entity<SettingsScreen>, Entity<ChatScreen>);

impl Shell {
    /// A shell showing `section`, around the agents monitor, Usage and Settings.
    pub fn new(section: Section, screens: Screens, mode: Option<Mode>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (agents, usage, settings, chat) = screens;
        // "Details ›" on Settings opens that provider on Usage.
        cx.subscribe_in(&settings, window, |shell, _, event, window, cx| match *event {
            SettingsEvent::OpenProvider(provider) => {
                shell.open(Page::Usage, window, cx);
                shell.usage.update(cx, |usage, cx| usage.open(provider, window, cx));
            }
            // "Use Codex in this chat" on the setup sheet's last step.
            SettingsEvent::UseInChat(_) => shell.open(Page::Chat, window, cx),
            // "Change" beside the Workspace folder: the folder is Chat's, so Chat's picker.
            SettingsEvent::ChangeFolder => {
                shell.open(Page::Chat, window, cx);
                shell.chat.update(cx, |chat, cx| chat.open_folder(window, cx));
            }
        })
        .detach();
        // "Hide in Settings" on a provider's notice opens where providers are switched.
        cx.subscribe_in(&usage, window, |shell, _, event, window, cx| match *event {
            UsageEvent::HideInSettings(_) => {
                shell.open(Page::Settings, window, cx);
                shell.settings.update(cx, |settings, cx| settings.open(flashboard_settings::domain::page::Page::Providers, cx));
            }
        })
        .detach();
        // "Review changes" in Chat's rail and "Changes" in an agent's peek open the sheet.
        cx.subscribe_in(&chat, window, |shell, _, request: &OpenChanges, window, cx| shell.show_changes(request.clone(), window, cx)).detach();
        cx.subscribe_in(&agents, window, |shell, _, request: &OpenChanges, window, cx| shell.show_changes(request.clone(), window, cx)).detach();
        // "New" on the board's rail and "Start a session" on the empty board start one in Chat.
        cx.subscribe_in(&agents, window, |shell, _, _: &StartSession, window, cx| {
            shell.open(Page::Chat, window, cx);
            shell.chat.update(cx, |chat, cx| chat.new_session(cx));
        })
        .detach();
        // "Set up" on a provider that is not ready in Chat's model picker opens where providers are set up.
        cx.subscribe_in(&chat, window, |shell, _, _: &flashboard_chat::interface::models::OpenSetup, window, cx| {
            shell.open(Page::Settings, window, cx);
            shell.settings.update(cx, |settings, cx| settings.open(flashboard_settings::domain::page::Page::Providers, cx));
        })
        .detach();
        let mut layers = crate::keymap::Layers::default();
        layers.visit(section.active(false));
        // Every window follows the saved zoom, from its first frame.
        crate::zoom::adopt(window, crate::window::ports(cx).feed.settings().zoom_pct);
        // Chat's drawers and sheets cover the header: the shell draws them (`Self::lifted`), so
        // it draws again whenever Chat changes what is open.
        chat.update(cx, |chat, _| chat.lift());
        cx.observe(&chat, |_, _, cx| cx.notify()).detach();
        // A pane the side chat (or a hide) took out of the rail's place stops drawing frames.
        cx.observe_in(&chat, window, |shell, _, window, cx| shell.sync_panes(window, cx)).detach();
                let (scheduled, entry) = crate::window::scheduled(cx);
        // The entry draws lit while Chat shows the page; opening a session takes the page away.
        cx.observe(&chat, |shell, chat, cx| {
            let on = chat.read(cx).has_side_page();
            shell.scheduled.update(cx, |page, cx| page.set_shown(on, cx));
        })
        .detach();
        cx.subscribe_in(&entry, window, |shell, _, _: &OpenScheduled, window, cx| shell.open_scheduled(window, cx)).detach();
        cx.subscribe_in(&scheduled, window, |shell, _, event: &PageEvent, window, cx| match event {
            PageEvent::OpenSession(path) => {
                shell.chat.update(cx, |chat, cx| {
                    if !chat.open_session_at(path, cx) {
                        chat.set_side_page(None, cx);
                    }
                });
                shell.focus_page(window, cx);
            }
            PageEvent::Say(words) => shell.say(words.clone(), cx),
        })
        .detach();
        let toasts = waffle::toast::stack(mode, cx);
        let mut shell = Self { section, agents, usage, settings, chat, mode, focus: cx.focus_handle(), layers, changes: None, toasts, docks: Vec::new(), panes: Vec::new(), scheduled, sidebar: Sidebar::default() };
        shell.greet_first(cx);
        shell.open_terminal_frame(window, cx);
        shell.open_pane_frame(window, cx);
        shell
    }

    /// Shows a toast saying `words`.
    pub(crate) fn say(&mut self, words: impl Into<gpui::SharedString>, cx: &mut Context<Self>) {
        self.toasts.update(cx, |toasts, cx| {
            toasts.push(waffle::toast::Toast::new(words).tone(waffle::toast::Tone::Info), cx);
        });
    }

    /// Opens the Changes sheet over the page, under the header.
    pub fn show_changes(&mut self, request: OpenChanges, window: &mut Window, cx: &mut Context<Self>) {
        let t = Waffle::for_window(self.mode, window);
        let sheet = cx.new(|cx| ChangesSheet::new(request.ports, request.opening, t, cx));
        cx.subscribe_in(&sheet, window, |shell, _, event: &SheetEvent, window, cx| match event {
            SheetEvent::Close => {
                shell.changes = None;
                shell.focus_page(window, cx);
                cx.notify();
            }
            SheetEvent::SendComments(text) => {
                // One message to the session's agent; the sheet stays open on its lines.
                let text = text.clone();
                shell.chat.update(cx, |chat, cx| chat.send_message(&text, cx));
            }
            SheetEvent::Merge => {
                shell.changes = None;
                shell.focus_page(window, cx);
                shell.chat.update(cx, |chat, cx| chat.merge_into_base(window, cx));
                cx.notify();
            }
        })
        .detach();
        window.focus(&sheet.focus_handle(cx), cx);
        self.changes = Some(sheet);
        cx.notify();
    }

    /// Shows `page` and moves the keyboard focus into it.
    pub fn open(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        // One title per page ("Flashboard: Settings"), what the window list and a screen reader say.
        window.set_window_title(&format!("Flashboard: {}", page.label()));
        self.layers.visit(page);
        self.section = Section::of(page);
        self.changes = None;
        self.focus_page(window, cx);
        cx.notify();
    }

    /// Opens Chat's Scheduled page (the entry under the sessions heading, Mod Shift S).
    pub fn open_scheduled(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (folder, _, _) = self.chat.read(cx).session_folder(cx);
        let home = std::env::var("HOME").ok();
        let folder = flashboard_settings::domain::folder::tilde(&folder.to_string_lossy(), home.as_deref());
        self.scheduled.update(cx, |page, _| page.set_folder(folder));
        let page = self.scheduled.clone();
        self.chat.update(cx, |chat, cx| chat.set_side_page(Some(page.into()), cx));
        self.open(Page::Chat, window, cx);
    }

    /// Mod N: a new scheduled task while the Scheduled page is up, else a new session.
    pub(crate) fn new_session_or_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.section == Section::Chat && self.chat.read(cx).has_side_page() {
            self.scheduled.update(cx, |page, cx| page.new_task(window, cx));
        } else {
            self.open(Page::Chat, window, cx);
            self.chat.update(cx, |chat, cx| chat.new_session(cx));
        }
    }

    /// What the page on screen asks to draw above the header: a drawer or sheet that covers
    /// the whole window. One layer for every page; a page that has such surfaces adds an arm.
    fn lifted(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        match self.section {
            Section::Chat if self.changes.is_none() => {
                let mut layer = self.chat.update(cx, |chat, cx| chat.lifted(window, cx));
                layer.extend(self.scheduled.update(cx, |page, cx| page.lifted(window, cx)));
                layer
            }
            _ => Vec::new(),
        }
    }

    /// Moves the keyboard focus into the page on screen.
    fn focus_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.section == Section::Monitor {
            // The board, unless an agent is open in the peek (Ctrl J, `--peek`).
            let screen = if self.agents.read(cx).monitor.peeked().is_some() { Screen::Chat } else { Screen::Board };
            self.agents.update(cx, |agents, _| agents.monitor.show(screen));
            window.focus(&self.agents.focus_handle(cx), cx);
        } else if self.section == Section::Settings {
            window.focus(&self.settings.focus_handle(cx), cx);
        } else if self.section == Section::Chat && self.chat.read(cx).has_side_page() {
            window.focus(&self.scheduled.focus_handle(cx), cx);
        } else if self.section == Section::Chat {
            window.focus(&self.chat.focus_handle(cx), cx);
        } else {
            window.focus(&self.focus, cx);
        }
    }

    fn next_waiting(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open(Page::Agents, window, cx);
        self.agents.update(cx, |agents, cx| {
            agents.next_waiting();
            cx.notify();
        });
    }
}

impl Focusable for Shell {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.mode, window);
        // The branch views (rail block, peek link, sheet) poll git only while one is on screen.
        changes::interface::watch::set_visible(cx, self.changes.is_some() || matches!(self.section, Section::Chat | Section::Monitor));
        // The side panel takes its room first, so every page lays out in what is left of it.
        let shape = self.sidebar_shape(window);
        waffle::zoom::set_sidebar(window, shape.width());
        let (side, drawer) = self.sidebar_view(shape, &t, cx);
        let lifted = self.lifted(window, cx);
        let body = match self.section {
            Section::Monitor => self.agents.clone().into_any_element(),
            Section::Chat => self.chat.clone().into_any_element(),
            Section::Usage => self.usage.clone().into_any_element(),
            Section::Settings => self.settings.clone().into_any_element(),
        };
        div()
            .key_context(if self.section == Section::Usage { "Flashboard UsageScreen" } else { "Flashboard" })
            .track_focus(&self.focus)
            .map(waffle::focus::tab_navigation)
            // "Next waiting" from a page the monitor is not on, and the keymap's commands.
            .on_action(cx.listener(|this, _: &NextWaiting, window, cx| this.next_waiting(window, cx)))
            .map(|root| crate::keymap::attach(root, cx))
            .relative()
            .flex()
            .size_full()
            .bg(t.paper)
            .text_color(t.ink)
            .font(root_font())
            .text_size(px(14.0))
            .line_height(px(20.0))
            .child(side)
            .child(
                div().relative().flex().flex_col().flex_1().min_w_0().h_full().child(match self.changes.clone() {
                    // The sheet fills the room beside the side panel.
                    // The page under it is not drawn at all: the sheet covers it, and its scene is the costliest frame there is.
                    Some(sheet) => div().relative().flex().flex_col().flex_1().min_h_0().child(div().size_full().child(sheet)).into_any_element(),
                    None => body,
                }),
            )
            .children(drawer)
            .children(lifted)
            .children(self.layers.views())
            .child(self.toasts.clone())
    }
}
