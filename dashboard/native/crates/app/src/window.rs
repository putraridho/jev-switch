//! Opening the window: fonts, keys, the window (1440 × 900 unless asked otherwise, the size
//! every number in the specs is given at) and the shell inside it.

use flashboard_agents::interface::screen::{self as agents, AgentsScreen, Start};
use flashboard_settings::domain::page::Page as SettingsPage;
use flashboard_settings::interface::keys as settings_keys;
use flashboard_settings::interface::screen::SettingsScreen;
use flashboard_usage::interface::keys as usage_keys;
use flashboard_usage::interface::page::UsagePage;
use jev_usage_core::ipc::ProviderKey;
use gpui::{prelude::*, px, App, Bounds, Focusable, WindowBounds, WindowOptions};
use waffle::{fonts, Mode};

use crate::nav::{Page, Section};
use crate::services::Services;
use crate::shell::Shell;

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
    /// The window's size in px.
    pub size: (f32, f32),
}

/// The size every number in the specs is given at.
pub const DESIGN_SIZE: (f32, f32) = (1440.0, 900.0);

/// The app's id on Linux (the window class) and its title.
pub const APP_ID: &str = "flashboard";

/// Opens the Flashboard window.
pub fn open(
    cx: &mut App,
    services: Services,
    mode: Option<Mode>,
    opening: Opening,
) -> gpui::Result<()> {
    fonts::load(cx)?;
    agents::bind_keys(cx);
    usage_keys::bind(cx);
    settings_keys::bind(cx);
    waffle::field::bind_keys(cx);
    let bounds = Bounds::centered(None, gpui::size(px(opening.size.0), px(opening.size.1)), cx);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            app_id: Some(APP_ID.to_owned()),
            ..Default::default()
        },
        move |window, cx| {
            let start = match opening.page {
                Page::Agents => Start::Board,
                _ => opening.agents,
            };
            let Services { agents, control, usage, settings } = services;
            let agents = cx.new(|cx| AgentsScreen::new(agents, control, mode, start, cx));
            let usage = cx.new(|cx| UsagePage::new(usage, mode, cx));
            if let Some(provider) = opening.provider {
                usage.update(cx, |page, cx| page.open(provider, window, cx));
            }
            let settings = cx.new(|cx| {
                let mut screen = SettingsScreen::new(settings, opening.settings.unwrap_or(SettingsPage::Providers), mode, cx);
                if opening.settings.is_none() {
                    screen.show_index(cx);
                }
                screen
            });
            let focus = match Section::of(opening.page) {
                Section::Monitor => Some(agents.focus_handle(cx)),
                Section::Settings => Some(settings.focus_handle(cx)),
                Section::Usage => None,
            };
            let shell = cx.new(|cx| Shell::new(Section::of(opening.page), (agents, usage, settings), mode, window, cx));
            let focus = focus.unwrap_or_else(|| shell.focus_handle(cx));
            window.focus(&focus, cx);
            shell
        },
    )
    .detach_and_log_err(cx);
    Ok(())
}
