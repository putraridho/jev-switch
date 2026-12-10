//! The app's side of the keyboard model: the shell's own commands (pages, back and forward,
//! regions, refresh), the keys that are not commands, the palette's entries, and the layers
//! (palette, cheatsheet) the shell draws over the page. Every default key lives in
//! `flashboard-command`'s catalog; this module only says what each command does here.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use command::application::palette::{commands, Entry, Goal, Mode, Section};
use command::application::ports::KeymapStore;
use command::infrastructure::file::KeymapFile;
use command::interface::cheatsheet::{Cheatsheet, CheatsheetEvent};
use command::interface::palette::{Cheatsheet as ShowCheatsheet, GoTo, OpenPalette, Palette, PaletteEvent, Recent};
use command::Platform;
use flashboard_settings::domain::page::{Group as SettingsGroup, Page as SettingsPage};
use gpui::{prelude::*, AnyElement, App, Context, Div, Entity, FocusHandle, Focusable, Global, Window};

use crate::nav::{Page, Section as Body};
use crate::shell::Shell;

#[allow(clippy::disallowed_types, missing_docs)]
mod keys {
    use gpui::actions;

    actions!(flashboard, [GoUsage, GoChat, GoAgents, GoSettings, NewSession, Back, Forward, NextRegion, PreviousRegion, RefreshUsage]);
}
pub use keys::*;

/// The keys that are not commands: text editing, menus, the palette's arrows, and each page's
/// Escape. Binding the keymap again clears every key, so these are bound with it.
pub fn fixed(cx: &mut App) {
    waffle::field::bind_keys(cx);
    waffle::menu::bind_keys(cx);
    flashboard_settings::interface::keys::bind(cx);
    flashboard_usage::interface::keys::bind(cx);
    command::interface::palette::bind_keys(cx);
}

/// Starts the live keymap: the defaults bound now, `keymap.json` in `folder` read (and
/// watched) off the UI thread. `singles` is the single-key switch.
pub fn start(cx: &mut App, singles: bool, folder: Option<PathBuf>) {
    let platform = cx.try_global::<Frame>().and_then(|frame| frame.platform).unwrap_or_else(Platform::current);
    let store = folder.map(|folder| Arc::new(KeymapFile::new(folder.join("keymap.json"), platform)) as Arc<dyn KeymapStore>);
    command::init(cx, platform, singles, store, Rc::new(fixed));
}

/// What a design frame asks the window to show on open (`--palette`, `--cheatsheet`,
/// `--platform`).
#[derive(Clone, Debug, Default)]
pub struct Frame {
    /// The keys drawn for this system instead of this machine's.
    pub platform: Option<Platform>,
    /// A layer open over the page.
    pub layer: Option<Layer>,
}

/// A layer over the page.
#[derive(Clone, Debug)]
pub enum Layer {
    /// The palette with this typed.
    Palette(String),
    /// The cheatsheet.
    Cheatsheet,
}

impl Global for Frame {}

/// The shell's layers and its history.
#[derive(Default)]
pub struct Layers {
    palette: Option<Entity<Palette>>,
    sheet: Option<Entity<Cheatsheet>>,
    back: Vec<Page>,
    forward: Vec<Page>,
    current: Option<Page>,
}

impl Layers {
    /// Notes that `page` is now on screen: Back returns to the page before.
    pub fn visit(&mut self, page: Page) {
        if self.current == Some(page) {
            return;
        }
        self.back.extend(self.current.replace(page));
        self.forward.clear();
    }

    /// The page Back (or Forward) goes to, moving along the history.
    fn step(&mut self, back: bool) -> Option<Page> {
        let (from, to) = if back { (&mut self.back, &mut self.forward) } else { (&mut self.forward, &mut self.back) };
        let page = from.pop()?;
        to.extend(self.current.replace(page));
        Some(page)
    }

    /// The layers to draw over the page.
    pub fn views(&self) -> Vec<AnyElement> {
        let mut views = Vec::new();
        views.extend(self.palette.clone().map(IntoElement::into_any_element));
        views.extend(self.sheet.clone().map(IntoElement::into_any_element));
        views
    }
}

impl Shell {
    /// The key contexts of the screen on show: which commands the palette and the cheatsheet
    /// list besides the ones that work everywhere.
    fn contexts(&self) -> Vec<&'static str> {
        use command::catalog::{AGENTS, APPROVAL_CARD, SETTINGS};
        match self.section {
            Body::Monitor => vec![AGENTS, APPROVAL_CARD],
            Body::Settings => vec![SETTINGS],
            Body::Chat | Body::Usage => Vec::new(),
        }
    }

    fn screen_name(&self) -> &'static str {
        self.section.active(false).label()
    }

    /// The focus handle of the page on show.
    fn page_focus(&self, cx: &App) -> FocusHandle {
        match self.section {
            Body::Monitor => self.agents.focus_handle(cx),
            Body::Settings => self.settings.focus_handle(cx),
            Body::Chat => self.chat.focus_handle(cx),
            Body::Usage => self.focus.clone(),
        }
    }

    /// What the palette lists: this screen's commands, every agent, every Settings page.
    fn palette_entries(&self, cx: &mut Context<Self>) -> Vec<Entry> {
        let this = cx.entity().downgrade();
        let mut entries = Vec::new();
        for place in self.agents.read(cx).places() {
            let open = |main: bool| {
                let this = this.clone();
                let id = place.id;
                Goal::Open(Rc::new(move |window: &mut Window, cx: &mut App| {
                    this.update(cx, |shell, cx| {
                        shell.open(Page::Agents, window, cx);
                        shell.agents.update(cx, |agents, cx| {
                            agents.go_to(id, main);
                            cx.notify();
                        });
                    })
                    .ok();
                }))
            };
            entries.push(Entry {
                section: if place.waiting { Section::Waiting } else { Section::Agents },
                title: place.title.clone(),
                meta: place.meta.clone(),
                keys: Vec::new(),
                urgent: place.waiting,
                goal: open(false),
                main: Some(open(true)),
            });
        }
        for (id, title, meta) in self.chat.read(cx).session_places() {
            let this = this.clone();
            entries.push(Entry {
                section: Section::Sessions,
                title,
                meta,
                keys: Vec::new(),
                urgent: false,
                goal: Goal::Open(Rc::new(move |window: &mut Window, cx: &mut App| {
                    this.update(cx, |shell, cx| {
                        shell.open(Page::Chat, window, cx);
                        shell.chat.update(cx, |chat, cx| chat.open_session(id, cx));
                    })
                    .ok();
                })),
                main: None,
            });
        }
        entries.extend(commands(command::keymap(cx), &self.contexts()));
        for group in SettingsGroup::ALL {
            for &page in group.pages() {
                let this = this.clone();
                entries.push(Entry {
                    section: Section::Settings,
                    title: page.title().to_owned(),
                    meta: format!("Settings › {}", group.name()),
                    keys: Vec::new(),
                    urgent: false,
                    goal: Goal::Open(Rc::new(move |window: &mut Window, cx: &mut App| {
                        this.update(cx, |shell, cx| shell.show_settings(page, window, cx)).ok();
                    })),
                    main: None,
                });
            }
        }
        entries
    }

    fn show_settings(&mut self, page: SettingsPage, window: &mut Window, cx: &mut Context<Self>) {
        self.open(Page::Settings, window, cx);
        self.settings.update(cx, |settings, cx| settings.open(page, cx));
    }

    /// Opens the palette in `mode` with the `nth` entry highlighted, or closes it when open.
    fn toggle_palette(&mut self, mode: Mode, nth: usize, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Palette>> {
        if self.layers.palette.take().is_some() {
            cx.notify();
            return None;
        }
        self.layers.sheet = None;
        let entries = self.palette_entries(cx);
        let theme = self.mode;
        let palette = cx.new(|cx| Palette::open(entries, mode, theme, window, cx));
        cx.subscribe_in(&palette, window, |shell, _, event, _, cx| match event {
            PaletteEvent::Done => {
                shell.layers.palette = None;
                cx.notify();
            }
        })
        .detach();
        if nth > 0 {
            palette.update(cx, |palette, cx| palette.select(nth, cx));
        }
        self.layers.palette = Some(palette.clone());
        cx.notify();
        Some(palette)
    }

    /// Opens the cheatsheet, or closes it when open.
    fn toggle_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.layers.sheet.take().is_some() {
            cx.notify();
            return;
        }
        self.layers.palette = None;
        let (screen, active, theme) = (self.screen_name(), self.contexts(), self.mode);
        let sheet = cx.new(|cx| Cheatsheet::open(screen, active, theme, window, cx));
        cx.subscribe_in(&sheet, window, |shell, _, event, window, cx| {
            shell.layers.sheet = None;
            if *event == CheatsheetEvent::OpenSettings {
                shell.show_settings(SettingsPage::Keyboard, window, cx);
            }
            cx.notify();
        })
        .detach();
        self.layers.sheet = Some(sheet);
        cx.notify();
    }

    /// Back or Forward along the pages visited.
    fn step(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(page) = self.layers.step(back) {
            self.open(page, window, cx);
        }
    }

    /// F6: from the page to the header, from the header to the page.
    fn next_region(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let page = self.page_focus(cx);
        if page.contains_focused(window, cx) {
            window.focus(&self.focus, cx);
            window.focus_next(cx);
        } else {
            window.focus(&page, cx);
        }
    }

    /// Opens what a design frame asked for.
    pub(crate) fn open_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(layer) = cx.try_global::<Frame>().and_then(|frame| frame.layer.clone()) else {
            return;
        };
        match layer {
            Layer::Palette(query) => {
                if let Some(palette) = self.toggle_palette(Mode::All, 0, window, cx) {
                    palette.update(cx, |palette, cx| palette.set_query(&query, window, cx));
                }
            }
            Layer::Cheatsheet => self.toggle_sheet(window, cx),
        }
    }
}

/// Makes the shell answer the keymap's commands.
pub fn attach(root: Div, cx: &mut Context<Shell>) -> Div {
    root.on_action(cx.listener(|shell, _: &OpenPalette, window, cx| {
        shell.toggle_palette(Mode::All, 0, window, cx);
    }))
    .on_action(cx.listener(|shell, _: &GoTo, window, cx| {
        // Chat has its own session search (the column's field, or the drawer); elsewhere the
        // palette lists the agents and sessions.
        if shell.section == Body::Chat && shell.layers.palette.is_none() {
            shell.chat.update(cx, |chat, cx| chat.search_sessions(window, cx));
        } else {
            shell.toggle_palette(Mode::Places, 0, window, cx);
        }
    }))
    .on_action(cx.listener(|shell, _: &Recent, window, cx| {
        shell.toggle_palette(Mode::Places, 1, window, cx);
    }))
    .on_action(cx.listener(|shell, _: &ShowCheatsheet, window, cx| shell.toggle_sheet(window, cx)))
    .on_action(cx.listener(|shell, _: &NewSession, window, cx| {
        shell.open(Page::Chat, window, cx);
        shell.chat.update(cx, |chat, cx| chat.new_session(cx));
    }))
    .on_action(cx.listener(|shell, _: &GoUsage, window, cx| shell.open(Page::Usage, window, cx)))
    .on_action(cx.listener(|shell, _: &GoChat, window, cx| shell.open(Page::Chat, window, cx)))
    .on_action(cx.listener(|shell, _: &GoAgents, window, cx| shell.open(Page::Agents, window, cx)))
    .on_action(cx.listener(|shell, _: &GoSettings, window, cx| shell.open(Page::Settings, window, cx)))
    .on_action(cx.listener(|shell, _: &Back, window, cx| shell.step(true, window, cx)))
    .on_action(cx.listener(|shell, _: &Forward, window, cx| shell.step(false, window, cx)))
    .on_action(cx.listener(|shell, _: &NextRegion, window, cx| shell.next_region(window, cx)))
    .on_action(cx.listener(|shell, _: &PreviousRegion, window, cx| shell.next_region(window, cx)))
    .on_action(cx.listener(|shell, _: &RefreshUsage, _, cx| shell.usage.read(cx).refresh_all()))
}
