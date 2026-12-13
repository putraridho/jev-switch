//! The app's windows (DESIGN 9.13, 8.8): fonts and keys, the pages (made once and kept for
//! as long as the app runs), the main window around them (1440 × 900 unless asked otherwise,
//! the size every number in the specs is given at) and the tray window (360 × 480).
//!
//! Closing the main window with "Keep running in the tray" on and a tray present closes the
//! window only: the pages and the services keep running, the service polls at its hidden
//! cadence, and the window comes back where it was, on the page asked for (the first close
//! says so once). Without a tray, closing quits.

use flashboard_schedule::interface::entry::ScheduledEntry;
use flashboard_schedule::interface::page::ScheduledPage;
use std::rc::Rc;

use flashboard_agents::domain::agent::AgentId;
use flashboard_agents::interface::screen::{AgentsScreen, Start};
use flashboard_settings::domain::page::Page as SettingsPage;
use flashboard_settings::interface::screen::SettingsScreen;
use flashboard_usage::interface::page::UsagePage;
use gpui::{
    point, prelude::*, px, App, Bounds, Focusable, Global, Pixels, QuitMode, Window, WindowBounds, WindowHandle, WindowKind,
    WindowOptions,
};
use jev_usage_core::ipc::{ProviderKey, Route, SettingsPatch};
use waffle::{fonts, Mode};

use crate::nav::{Page, Section};
use crate::services::Services;
use crate::shell::{Screens, Shell};
use crate::tray::menu::TrayAction;
use crate::tray::native::TrayEvent;
use crate::tray::quit as tray_quit;
use crate::tray::window::{self as tray_window, TrayWindow};
use crate::tray::{self, TrayPorts};

/// What the window shows first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opening {
    /// The page.
    pub page: Page,
    /// Where the agents monitor starts.
    pub agents: Start,
    /// A provider's page open on Usage.
    pub provider: Option<ProviderKey>,
    /// The Settings page open; `None` opens Settings' index at compact, else Providers.
    pub settings: Option<SettingsPage>,
    /// A state of the Settings page to open in (`--settings mcp-detail`, `providers-setup-key`):
    /// the part of the slug after the page's name.
    pub detail: Option<&'static str>,
    /// The window's size in px.
    pub size: (f32, f32),
}

/// The size every number in the specs is given at.
pub const DESIGN_SIZE: (f32, f32) = (1440.0, 900.0);

/// The app's id on Linux (the window class) and its title.
pub const APP_ID: &str = "flashboard";

/// Where the main window opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// A page.
    Page(Page),
    /// A provider's page on Usage.
    Provider(ProviderKey),
}

impl Target {
    /// Where a tray row or a notification's route goes (the same routes the Tauri shell
    /// parses).
    pub fn of(route: Route) -> Self {
        match route {
            Route::Overview => Self::Page(Page::Usage),
            Route::Chat => Self::Page(Page::Chat),
            Route::Settings => Self::Page(Page::Settings),
            Route::Provider { provider } => Self::Provider(provider),
        }
    }

    fn page(self) -> Page {
        match self {
            Self::Page(page) => page,
            Self::Provider(_) => Page::Usage,
        }
    }
}

/// The app: its pages, kept across windows, and its windows.
struct Flashboard {
    screens: Screens,
    ports: Rc<TrayPorts>,
    mode: Option<Mode>,
    size: (f32, f32),
    /// The page the main window opens on when nothing else is asked.
    last: Target,
    /// Where the main window was when it last closed.
    placement: Option<Bounds<Pixels>>,
    /// A Changes sheet the first window opens with (`--changes`).
    first_sheet: Option<changes::interface::sheet::OpenChanges>,
    main: Option<WindowHandle<Shell>>,
    tray_window: Option<WindowHandle<TrayWindow>>,
    /// Chat's Scheduled page and its entry under the sessions heading, kept across windows.
    scheduled: Scheduled,
}

/// The Scheduled page and its entry.
pub type Scheduled = (gpui::Entity<ScheduledPage>, gpui::Entity<ScheduledEntry>);

/// The Scheduled page and its entry, made once at start.
pub fn scheduled(cx: &App) -> Scheduled {
    app(cx).scheduled.clone()
}

impl Global for Flashboard {}

fn app(cx: &App) -> &Flashboard {
    cx.global::<Flashboard>()
}

/// Loads the fonts, starts the keymap and makes the pages over `services`, without opening a
/// window; [`show`] opens one. Windows close without quitting: the main window's close
/// button decides ([`close_requested`]).
pub fn start(cx: &mut App, services: Services, mode: Option<Mode>, opening: Opening) -> gpui::Result<()> {
    fonts::load(cx)?;
    cx.set_text_rendering_mode(gpui::TextRenderingMode::Grayscale);
    waffle::motion::init(cx);
    cx.set_quit_mode(QuitMode::Explicit);
    // No window yet: the repaint timers sleep until the first one opens.
    waffle::presence::set_shown(cx, false);
    // A closed window's handle is dropped; with no window left the service slows down.
    cx.on_window_closed(|cx, id| {
        let flashboard = cx.global_mut::<Flashboard>();
        if flashboard.main.is_some_and(|h| h.window_id() == id) {
            flashboard.main = None;
        }
        if flashboard.tray_window.is_some_and(|h| h.window_id() == id) {
            flashboard.tray_window = None;
        }
        if flashboard.main.is_none() && flashboard.tray_window.is_none() {
            flashboard.ports.cadence.window_shown(false);
            waffle::presence::set_shown(cx, false);
        }
    })
    .detach();
    let start = match (opening.page, opening.agents) {
        (Page::Agents, Start::Chat) => Start::Board,
        (_, start) => start,
    };
    let Services { agents, control, usage, settings, tray, chat, changes, agent_changes, first_sheet, schedule, phone: _ } = services;
    let is_live = chat.preview == flashboard_chat::application::ports::Preview::Live;
    let chat = cx.new(|cx| flashboard_chat::interface::screen::ChatScreen::new(chat, mode, cx));
    if is_live {
        let saved = tray.feed.settings().panels;
        let to_stored = |p: jev_usage_core::settings::PanelSize| waffle::split::Stored {
            width: p.width.map(|w| w as f32),
            folded: p.collapsed,
        };
        let initial = flashboard_chat::domain::layout::PanelSizes {
            sessions: to_stored(saved.chat_sidebar),
            rail: to_stored(saved.chat_rail),
        };
        chat.update(cx, |chat, cx| {
            chat.set_panel_sizes(initial, cx);
            chat.on_panel_sizes(Rc::new(|sizes, cx| {
                let ports = crate::window::ports(cx);
                let mut panels = ports.feed.settings().panels;
                let from_stored = |s: waffle::split::Stored| jev_usage_core::settings::PanelSize {
                    width: s.width.map(|w| w.round().clamp(0.0, u16::MAX as f32) as u16),
                    collapsed: s.folded,
                };
                panels.chat_sidebar = from_stored(sizes.sessions);
                panels.chat_rail = from_stored(sizes.rail);
                ports.save(jev_usage_core::settings::SettingsPatch { panels: Some(panels), ..Default::default() }, cx);
            }));
        });
    }
    // The scheduler starts with the app, window or not: tasks run from the tray too.
    let page = cx.new(|cx| ScheduledPage::new(schedule, mode, cx));
    let entry = cx.new(|cx| ScheduledEntry::new(page.clone(), mode, cx));
    chat.update(cx, |chat, cx| chat.set_sessions_entry(Some(entry.clone().into()), cx));
    let agents = cx.new(|cx| AgentsScreen::new(agents, control, mode, start, cx));
    chat.update(cx, |chat, cx| chat.set_changes(changes, cx));
    agents.update(cx, |agents, cx| agents.set_changes(agent_changes, cx));
    let usage = cx.new(|cx| UsagePage::new(usage, mode, cx));
    let settings = cx.new(|cx| {
        let mut screen = SettingsScreen::new(settings, opening.settings.unwrap_or(SettingsPage::Providers), mode, cx);
        if opening.settings.is_none() {
            screen.show_index(cx);
        }
        if let Some(state) = opening.detail {
            screen.show_state(state, cx);
        }
        screen
    });
    crate::notify::follow_monitor(cx, &agents);
    // Every key: the commands from the keymap (and `keymap.json`), and the fixed ones.
    let singles = tray.feed.settings().shortcuts;
    crate::keymap::start(cx, singles, jev_usage_io::wiring::app_dir());
    // ⌘C (Ctrl C) copies text selected with the mouse in the conversation.
    waffle::select::install(cx);
    // ⌘Q and the menu bar's Quit: a running turn is asked about first.
    cx.on_action(|_: &crate::keymap::Quit, cx| {
        request_quit(cx);
    });
    cx.set_menus([gpui::Menu { name: "Flashboard".into(), items: vec![gpui::MenuItem::action("Quit Flashboard", crate::keymap::Quit)], disabled: false }]);
    let last = opening.provider.map_or(Target::Page(opening.page), Target::Provider);
    cx.set_global(Flashboard {
        screens: (agents, usage, settings, chat),
        ports: Rc::new(tray),
        mode,
        size: opening.size,
        last,
        placement: None,
        first_sheet,
        main: None,
        tray_window: None,
        scheduled: (page, entry),
    });
    Ok(())
}

/// Starts the app and opens the main window as `opening` says.
pub fn open(cx: &mut App, services: Services, mode: Option<Mode>, opening: Opening) -> gpui::Result<()> {
    start(cx, services, mode, opening)?;
    show(cx, None);
    Ok(())
}

/// The usage service as the tray sees it.
pub fn ports(cx: &App) -> Rc<TrayPorts> {
    Rc::clone(&app(cx).ports)
}

/// Whether the main window is open.
pub fn shown(cx: &App) -> bool {
    app(cx).main.is_some()
}

/// Opens the main window at `target` (where it last was when `None`), or brings the open one
/// forward and moves it there.
pub fn show(cx: &mut App, target: Option<Target>) {
    if let Some(handle) = app(cx).main {
        let usage = app(cx).screens.1.clone();
        let moved = handle.update(cx, |shell, window, cx| {
            window.activate_window();
            if let Some(target) = target {
                go(shell, &usage, target, window, cx);
            }
        });
        if moved.is_ok() {
            return;
        }
        cx.global_mut::<Flashboard>().main = None;
    }
    let target = target.unwrap_or(app(cx).last);
    let flashboard = app(cx);
    let (screens, mode) = (flashboard.screens.clone(), flashboard.mode);
    let bounds = flashboard
        .placement
        .filter(|bounds| on_a_display(bounds, cx))
        .unwrap_or_else(|| Bounds::centered(None, gpui::size(px(flashboard.size.0), px(flashboard.size.1)), cx));
    flashboard.ports.cadence.window_shown(true);
    waffle::presence::set_shown(cx, true);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            app_id: Some(APP_ID.to_owned()),
            titlebar: Some(gpui::TitlebarOptions { title: Some("Flashboard".into()), ..Default::default() }),
            window_min_size: Some(gpui::size(px(MIN_SIZE.0), px(MIN_SIZE.1))),
            ..Default::default()
        },
        move |window, cx| {
            let (agents, usage, settings, chat) = screens;
            let page = target.page();
            let shell = cx.new(|cx| Shell::new(Section::of(page), (agents.clone(), usage.clone(), settings.clone(), chat.clone()), mode, window, cx));
            shell.update(cx, |shell, cx| {
                go(shell, &usage, target, window, cx);
                shell.open_frame(window, cx);
                if let Some(request) = cx.global_mut::<Flashboard>().first_sheet.take() {
                    shell.show_changes(request, window, cx);
                }
            });
            // How long the window took to draw its first frame (the smoke test's budget).
            let began = std::time::Instant::now();
            window.on_next_frame(move |_, _| {
                let took_ms = u32::try_from(began.elapsed().as_millis()).unwrap_or(u32::MAX);
                jev_usage_io::diag::emit(jev_usage_io::diag::DiagEvent::WindowReady { took_ms });
            });
            window.on_window_should_close(cx, close_requested);
            let flashboard = cx.global_mut::<Flashboard>();
            flashboard.main = window.window_handle().downcast::<Shell>();
            flashboard.last = target;
            shell
        },
    )
    .detach_and_log_err(cx);
}

/// Moves the open window's shell to `target`, focus included.
fn go(shell: &mut Shell, usage: &gpui::Entity<UsagePage>, target: Target, window: &mut Window, cx: &mut gpui::Context<Shell>) {
    shell.open(target.page(), window, cx);
    match target {
        Target::Provider(provider) => usage.update(cx, |page, cx| page.open(provider, window, cx)),
        Target::Page(_) => {}
    }
}

/// Whether the middle of `bounds` is on a display that is still there.
fn on_a_display(bounds: &Bounds<Pixels>, cx: &App) -> bool {
    let middle = bounds.center();
    cx.displays().iter().any(|display| display.bounds().contains(&middle))
}

/// The main window's close button: with "Keep running in the tray" on and a tray present the
/// window closes and the app keeps running (saying so the first time); otherwise the app quits.
fn close_requested(window: &mut Window, cx: &mut App) -> bool {
    let ports = ports(cx);
    let settings = ports.feed.settings();
    if !(settings.close_to_tray && tray::installed(cx) && tray::host_seen(cx)) {
        // Closing quits; a running turn is asked about first, and the window stays meanwhile.
        return !request_quit(cx);
    }
    let flashboard = cx.global_mut::<Flashboard>();
    flashboard.placement = Some(window.bounds());
    if !settings.close_hint_seen {
        jev_usage_io::notifier::still_running_hint();
        ports.save(SettingsPatch { close_hint_seen: Some(true), ..SettingsPatch::default() }, cx);
    }
    true
}

/// The smallest the main window goes (the narrowest class the pages lay out for).
const MIN_SIZE: (f32, f32) = (320.0, 400.0);

/// The tray window's gap to the screen's edge and to the icon.
const EDGE: f32 = 8.0;
/// Room for the menu bar or a top panel when the tray doesn't say where its icon is.
const BAR: f32 = 32.0;

/// Where the tray window opens: under the icon when the click came from the top half of the
/// screen, above it from the bottom half; without a click, in the corner where the menu bar
/// (or the Windows notification area) is. Pure.
pub fn tray_window_bounds(display: Bounds<Pixels>, click: Option<(f32, f32)>) -> Bounds<Pixels> {
    let (w, h) = tray_window::SIZE;
    let (left, top) = (f32::from(display.origin.x), f32::from(display.origin.y));
    let (right, bottom) = (left + f32::from(display.size.width), top + f32::from(display.size.height));
    let (x, y) = match click {
        Some((x, y)) => {
            let below = y < (top + bottom) / 2.0;
            (x - w / 2.0, if below { y + EDGE * 2.0 } else { y - h - EDGE * 2.0 })
        }
        None if cfg!(target_os = "windows") => (right - w - EDGE, bottom - h - BAR - EDGE),
        None => (right - w - EDGE, top + BAR),
    };
    let x = x.clamp(left + EDGE, (right - w - EDGE).max(left));
    let y = y.clamp(top, (bottom - h).max(top));
    Bounds { origin: point(px(x), px(y)), size: gpui::size(px(w), px(h)) }
}

/// Opens the tray window (at `click`, in physical screen pixels, when the host says where
/// the icon was), or closes it when it is open.
pub fn toggle_tray_window(cx: &mut App, click: Option<(f64, f64)>) {
    if let Some(handle) = cx.global_mut::<Flashboard>().tray_window.take() {
        if handle.update(cx, |_, window, _| window.remove_window()).is_ok() {
            return;
        }
    }
    let flashboard = app(cx);
    let (ports, usage, mode) = (Rc::clone(&flashboard.ports), flashboard.screens.1.clone(), flashboard.mode);
    let Some(display) = cx.primary_display() else {
        return;
    };
    // The host's point is in physical pixels; GPUI places windows in logical ones, which
    // agree on the 1x screens a click position comes from (Linux and Windows hosts).
    let click = click.map(|(x, y)| (x as f32, y as f32));
    let bounds = tray_window_bounds(display.bounds(), click);
    ports.cadence.window_shown(true);
    waffle::presence::set_shown(cx, true);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            kind: WindowKind::PopUp,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            app_id: Some(APP_ID.to_owned()),
            ..Default::default()
        },
        move |window, cx| {
            let open: tray_window::Open = Rc::new(|route, window, cx| {
                window.remove_window();
                show(cx, Some(Target::of(route)));
            });
            let view = cx.new(|cx| {
                let view = TrayWindow::new(ports, usage, mode, open, cx);
                // Clicking anywhere else closes it, as a menu would.
                cx.observe_window_activation(window, |_, window, _| {
                    // A probe build keeps it open, so the probe can look at it from behind.
                    if !window.is_window_active() && !cfg!(feature = "probe") {
                        window.remove_window();
                    }
                })
                .detach();
                view
            });
            window.focus(&view.focus_handle(cx), cx);
            cx.global_mut::<Flashboard>().tray_window = window.window_handle().downcast::<TrayWindow>();
            view
        },
    )
    .detach_and_log_err(cx);
}

/// Does what the person did to the tray.
pub fn on_tray(event: TrayEvent, cx: &mut App) {
    let action = match event {
        TrayEvent::Click(at) => return toggle_tray_window(cx, at),
        TrayEvent::Menu(action) => action,
    };
    match action {
        TrayAction::Provider(provider) => show(cx, Some(Target::Provider(provider))),
        TrayAction::ChatWaiting => open_agent(cx, None),
        TrayAction::OpenChat => show(cx, Some(Target::Page(Page::Chat))),
        TrayAction::OpenDashboard => show(cx, None),
        TrayAction::Refresh => ports(cx).actions.refresh_all(),
        TrayAction::ToggleNotifications => {
            let ports = ports(cx);
            let on = ports.feed.settings().notifications;
            ports.save(SettingsPatch { notifications: Some(!on), ..SettingsPatch::default() }, cx);
        }
        TrayAction::Quit => {
            request_quit(cx);
        }
    }
}

/// The agents monitor, which knows which turns run and which agents wait.
pub fn agents(cx: &App) -> gpui::Entity<AgentsScreen> {
    app(cx).screens.0.clone()
}

/// Brings the window forward on the agents monitor with `agent` open in the peek, or the next
/// agent waiting when none is named (a click on a banner or the tray's waiting row).
pub fn open_agent(cx: &mut App, agent: Option<AgentId>) {
    agents(cx).update(cx, |agents, cx| {
        match agent {
            Some(id) => agents.go_to(id, false),
            None => agents.monitor.open_next_waiting(),
        }
        cx.notify();
    });
    show(cx, Some(Target::Page(Page::Agents)));
}

/// Quits, unless a turn Flashboard runs would be stopped: then the confirm window opens and
/// this returns `true` (a question is open, nothing quit).
pub fn request_quit(cx: &mut App) -> bool {
    let agents = agents(cx);
    let prompt = {
        let monitor = &agents.read(cx).monitor;
        tray_quit::prompt(&tray_quit::running_turns(&monitor.rail()))
    };
    let Some(prompt) = prompt else {
        cx.quit();
        return false;
    };
    let mode = app(cx).mode;
    open_quit_confirm(cx, prompt, mode);
    true
}

/// Opens the quit confirm in the middle of the primary display.
pub fn open_quit_confirm(cx: &mut App, prompt: tray_quit::Prompt, mode: Option<Mode>) {
    let (w, h) = tray_quit::SIZE;
    let bounds = match cx.primary_display() {
        Some(display) => Bounds::centered(Some(display.id()), gpui::size(px(w), px(h)), cx),
        None => Bounds { origin: point(px(0.0), px(0.0)), size: gpui::size(px(w), px(h)) },
    };
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            kind: WindowKind::PopUp,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            app_id: Some(APP_ID.to_owned()),
            ..Default::default()
        },
        move |window, cx| {
            let view = cx.new(|cx| tray_quit::QuitConfirm::new(prompt, mode, window, cx));
            window.focus(&view.focus_handle(cx), cx);
            view
        },
    )
    .detach_and_log_err(cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn display() -> Bounds<Pixels> {
        Bounds { origin: point(px(0.0), px(0.0)), size: gpui::size(px(1920.0), px(1080.0)) }
    }

    #[test]
    fn the_tray_window_opens_under_an_icon_at_the_top_and_above_one_at_the_bottom() {
        let top = tray_window_bounds(display(), Some((1800.0, 12.0)));
        assert_eq!(f32::from(top.origin.y), 28.0);
        assert_eq!(f32::from(top.origin.x), 1920.0 - 360.0 - EDGE, "kept on screen");
        let bottom = tray_window_bounds(display(), Some((900.0, 1070.0)));
        assert_eq!(f32::from(bottom.origin.y), 1070.0 - 480.0 - 16.0);
        assert_eq!(f32::from(bottom.origin.x), 720.0);
        assert_eq!((f32::from(bottom.size.width), f32::from(bottom.size.height)), tray_window::SIZE);
    }

    #[test]
    fn without_a_click_the_tray_window_sits_in_the_menu_bars_corner() {
        let corner = tray_window_bounds(display(), None);
        assert_eq!(f32::from(corner.origin.x), 1920.0 - 360.0 - EDGE);
    }

    #[test]
    fn a_route_lands_on_its_page() {
        assert_eq!(Target::of(Route::Overview), Target::Page(Page::Usage));
        assert_eq!(Target::of(Route::Chat), Target::Page(Page::Chat));
        assert_eq!(Target::of(Route::Provider { provider: ProviderKey::Codex }).page(), Page::Usage);
    }
}
