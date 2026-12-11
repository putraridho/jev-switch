//! The native tray icon and menu, through `tray-icon` (the crate the Tauri shell uses):
//! StatusNotifierItem over D-Bus on Linux (its own thread, no GTK), an `NSStatusItem` on
//! macOS and a notification-area icon on Windows. The icon is the one asset both shells show,
//! `jev_usage_core::tray_icon::render(SIZE)`, as a template image (macOS recolours it for the
//! menu bar). Clicks and menu picks arrive on the library's threads and are handed to the UI
//! thread through a channel.

use jev_usage_core::tray_icon::{render, SIZE};
use tokio::sync::mpsc::UnboundedSender;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use super::menu::{entries, Entry, TrayAction, TrayModel};

/// The tray icon's id, its tooltip and the item title hosts show.
const TITLE: &str = "Flashboard";

/// What the person did to the tray.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TrayEvent {
    /// Picked a menu row.
    Menu(TrayAction),
    /// Clicked the icon with the primary button (where the host delivers clicks), at this
    /// point in physical screen pixels (`None` when the host does not say).
    Click(Option<(f64, f64)>),
}

/// Why the tray could not be installed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayUnavailable(pub String);

/// The installed icon and the model its menu shows.
pub struct NativeTray {
    icon: TrayIcon,
    shown: TrayModel,
}

fn menu(model: &TrayModel) -> Result<Menu, TrayUnavailable> {
    let menu = Menu::new();
    let fail = |e: tray_icon::menu::Error| TrayUnavailable(e.to_string());
    for entry in entries(model) {
        match entry {
            Entry::Item { action, text } => menu.append(&MenuItem::with_id(action.id(), text, true, None)).map_err(fail)?,
            Entry::Check { action, text, checked } => {
                menu.append(&CheckMenuItem::with_id(action.id(), text, true, checked, None)).map_err(fail)?;
            }
            Entry::Separator => menu.append(&PredefinedMenuItem::separator()).map_err(fail)?,
        }
    }
    Ok(menu)
}

impl NativeTray {
    /// Creates the icon with `model`'s menu; events go to `events`. Call on the main thread
    /// once the event loop runs (macOS and Windows tie the icon to it).
    pub fn install(model: TrayModel, events: UnboundedSender<TrayEvent>) -> Result<Self, TrayUnavailable> {
        let icon = Icon::from_rgba(render(SIZE), SIZE, SIZE).map_err(|e| TrayUnavailable(e.to_string()))?;
        let picks = events.clone();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event: MenuEvent| {
            if let Some(action) = TrayAction::parse(&event.id.0) {
                let _ = picks.send(TrayEvent::Menu(action));
            }
        })));
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, position, .. } = event {
                let at = (position.x != 0.0 || position.y != 0.0).then_some((position.x, position.y));
                let _ = events.send(TrayEvent::Click(at));
            }
        }));
        let builder = TrayIconBuilder::new().with_id(TITLE);
        // Only the alpha carries the shape: macOS recolours a template for the menu bar.
        #[cfg(target_os = "macos")]
        let builder = builder.with_icon_templated(icon);
        #[cfg(not(target_os = "macos"))]
        let builder = builder.with_icon(icon);
        let builder = builder
            .with_tooltip(TITLE)
            .with_menu(Box::new(menu(&model)?))
            .with_menu_on_left_click(false);
        // The item's name on a StatusNotifier host; on macOS a title would be painted beside
        // the icon, and the design paints none.
        #[cfg(target_os = "linux")]
        let builder = builder.with_title(TITLE);
        let icon = builder
            .build()
            .map_err(|e| TrayUnavailable(e.to_string()))?;
        Ok(Self { icon, shown: model })
    }

    /// Shows `next`, touching the native menu only when it differs from what is shown.
    pub fn apply(&mut self, next: TrayModel) {
        if next == self.shown {
            return;
        }
        if let Ok(menu) = menu(&next) {
            self.icon.set_menu(Some(Box::new(menu)));
            self.shown = next;
        }
    }
}
