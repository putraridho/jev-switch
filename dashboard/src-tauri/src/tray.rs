//! The tray: menu rows and icon (DESIGN 9.11, 7.7). Linux hosts deliver menus, not clicks, so
//! everything is in the menu; a left click (where a host delivers one) shows or hides the
//! window.

use crate::tray_icon::{render, IconSpec};
use jev_usage_core::assess::Severity;
use jev_usage_core::ipc::{RefreshTarget, Route, Settings, SettingsPatch, Snapshot};
use jev_usage_core::provider::ProviderKey;
use jev_usage_core::text::{LocalTime, TrayRow};
use jev_usage_core::time::UnixSeconds;
use jev_usage_io::service::ServiceHandle;
use std::sync::{Mutex, OnceLock};
use tauri::menu::{CheckMenuItemBuilder, MenuBuilder, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconEvent};
use tauri::{AppHandle, Manager, Runtime};
use tokio::sync::watch;

/// The tray icon's id.
const TRAY_ID: &str = "flashboard";

/// Everything the tray shows. The tray is touched only when this value changes.
#[derive(Clone, PartialEq, Debug)]
pub struct TrayModel {
    /// The menu's provider rows.
    pub rows: Vec<TrayRow>,
    /// The icon.
    pub icon: IconSpec,
    /// The state of the Notifications checkbox.
    pub notifications: bool,
    /// "Chat · Claude is waiting for you" while a turn waits on the person.
    pub chat_waiting: Option<String>,
}

/// Why the tray could not be installed.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum TrayError {
    /// The tray icon could not be created.
    Unavailable,
}

/// What a menu row does.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum TrayAction {
    /// A provider row: opens that provider.
    Provider(ProviderKey),
    /// "Chat · … waiting": opens Chat with the approval.
    ChatWaiting,
    /// "Open dashboard": the window on its last view.
    OpenDashboard,
    /// "Open chat".
    OpenChat,
    /// "Refresh now".
    Refresh,
    /// The Notifications checkbox.
    ToggleNotifications,
    /// "Quit Flashboard" (asks first while a turn runs).
    Quit,
}

const PROVIDER_PREFIX: &str = "provider:";

impl TrayAction {
    /// The menu item id.
    pub fn id(self) -> String {
        match self {
            Self::Provider(p) => format!("{PROVIDER_PREFIX}{}", provider_slot(p)),
            Self::ChatWaiting => "chat-waiting".into(),
            Self::OpenDashboard => "open-dashboard".into(),
            Self::OpenChat => "open-chat".into(),
            Self::Refresh => "refresh".into(),
            Self::ToggleNotifications => "notifications".into(),
            Self::Quit => "quit".into(),
        }
    }

    /// The action of a menu item id; `None` for an id the tray did not make.
    pub fn parse(id: &str) -> Option<Self> {
        if let Some(slot) = id.strip_prefix(PROVIDER_PREFIX) {
            let slot: usize = slot.parse().ok()?;
            return ProviderKey::ALL.get(slot).copied().map(Self::Provider);
        }
        Some(match id {
            "chat-waiting" => Self::ChatWaiting,
            "open-dashboard" => Self::OpenDashboard,
            "open-chat" => Self::OpenChat,
            "refresh" => Self::Refresh,
            "notifications" => Self::ToggleNotifications,
            "quit" => Self::Quit,
            _ => return None,
        })
    }
}

fn provider_slot(p: ProviderKey) -> usize {
    ProviderKey::ALL.iter().position(|k| *k == p).unwrap_or(0)
}

/// Pure: rows from `core::text::tray_rows`, icon from the headline (5 % steps; the level as
/// a shape), and the chat's wait.
pub fn model(
    snapshot: &Snapshot,
    settings: &Settings,
    now: UnixSeconds,
    local: &dyn LocalTime,
    chat_waiting: Option<String>,
) -> TrayModel {
    let rows = jev_usage_core::text::tray_rows(snapshot, now, local, settings.hour_cycle);
    let icon = match &snapshot.headline {
        Some(headline) => IconSpec {
            used_step: u8::try_from((headline.used_bp / 500).min(20)).unwrap_or(20),
            level: headline.severity,
        },
        None => IconSpec {
            used_step: 0,
            level: Severity::Unknown,
        },
    };
    TrayModel {
        rows,
        icon,
        notifications: settings.notifications,
        chat_waiting,
    }
}

fn icon_image(spec: IconSpec) -> tauri::image::Image<'static> {
    tauri::image::Image::new_owned(render(spec, 64), 64, 64)
}

fn build_menu<R: Runtime>(
    app: &AppHandle<R>,
    model: &TrayModel,
) -> tauri::Result<tauri::menu::Menu<R>> {
    let item = |action: TrayAction, text: &str| MenuItemBuilder::with_id(action.id(), text).build(app);
    let mut menu = MenuBuilder::new(app);
    for row in &model.rows {
        menu = menu.item(&item(TrayAction::Provider(row.provider), &row.text)?);
    }
    if !model.rows.is_empty() {
        menu = menu.separator();
    }
    if let Some(waiting) = &model.chat_waiting {
        menu = menu
            .item(&item(TrayAction::ChatWaiting, &format!("◆ {waiting}"))?)
            .separator();
    }
    let notifications = CheckMenuItemBuilder::with_id(TrayAction::ToggleNotifications.id(), "Notifications")
        .checked(model.notifications)
        .build(app)?;
    menu.item(&item(TrayAction::OpenDashboard, "Open dashboard")?)
        .item(&item(TrayAction::OpenChat, "Open chat")?)
        .item(&item(TrayAction::Refresh, "Refresh now")?)
        .item(&notifications)
        .separator()
        .item(&item(TrayAction::Quit, "Quit Flashboard")?)
        .build()
}

/// Whether the tray icon was installed (closing hides to it only then).
pub fn installed<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.tray_by_id(TRAY_ID).is_some()
}

/// Creates the tray icon and its menu; id and title "Flashboard".
pub fn install<R: Runtime>(app: &AppHandle<R>) -> Result<(), TrayError> {
    let start = TrayModel {
        rows: Vec::new(),
        icon: IconSpec {
            used_step: 0,
            level: Severity::Unknown,
        },
        notifications: true,
        chat_waiting: None,
    };
    let menu = build_menu(app, &start).map_err(|_| TrayError::Unavailable)?;
    tauri::tray::TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon_image(start.icon))
        .tooltip(crate::app::PRODUCT_NAME)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            if let Some(action) = TrayAction::parse(event.id().as_ref()) {
                handle(app, action);
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                crate::window::toggle(tray.app_handle());
            }
        })
        .build(app)
        .map_err(|_| TrayError::Unavailable)?;
    Ok(())
}

/// Does what a menu row says.
pub fn handle<R: Runtime>(app: &AppHandle<R>, action: TrayAction) {
    match action {
        TrayAction::Provider(provider) => crate::window::open(app, Route::Provider { provider }),
        TrayAction::ChatWaiting | TrayAction::OpenChat => crate::window::open(app, Route::Chat),
        TrayAction::OpenDashboard => crate::window::show(app),
        TrayAction::Refresh => {
            if let Some(svc) = app.try_state::<ServiceHandle>() {
                let svc = svc.inner().clone();
                tauri::async_runtime::spawn(async move {
                    let _ = svc.refresh(RefreshTarget::All).await;
                });
            }
        }
        TrayAction::ToggleNotifications => {
            if let Some(svc) = app.try_state::<ServiceHandle>() {
                let svc = svc.inner().clone();
                tauri::async_runtime::spawn(async move {
                    let patch = SettingsPatch {
                        notifications: Some(!svc.settings().notifications),
                        ..SettingsPatch::default()
                    };
                    let _ = svc.update_settings(patch).await;
                });
            }
        }
        TrayAction::Quit => crate::window::request_quit(app),
    }
}

fn last_model() -> &'static Mutex<Option<TrayModel>> {
    static LAST: OnceLock<Mutex<Option<TrayModel>>> = OnceLock::new();
    LAST.get_or_init(|| Mutex::new(None))
}

/// Touches the menu and icon only when `next` differs from the model last applied.
pub fn apply<R: Runtime>(app: &AppHandle<R>, next: TrayModel) {
    let previous = {
        let mut last = last_model()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if last.as_ref() == Some(&next) {
            return;
        }
        last.replace(next.clone())
    };
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    if previous.as_ref().map(|p| p.icon) != Some(next.icon) {
        let _ = tray.set_icon(Some(icon_image(next.icon)));
    }
    if let Ok(menu) = build_menu(app, &next) {
        let _ = tray.set_menu(Some(menu));
    }
}

/// Keeps the tray in step with the snapshots, the settings and the chat's wait.
pub fn follow<R: Runtime>(
    app: AppHandle<R>,
    mut snapshots: watch::Receiver<Snapshot>,
    mut settings: watch::Receiver<Settings>,
    mut waiting: watch::Receiver<Option<String>>,
) {
    tauri::async_runtime::spawn(async move {
        let clock = jev_usage_io::clock::SystemClock;
        loop {
            let now = UnixSeconds(jev_usage_core::time::Clock::now(&clock).0 / 1000);
            let next = model(
                &snapshots.borrow(),
                &settings.borrow(),
                now,
                &crate::localtime::SystemLocalTime,
                waiting.borrow().clone(),
            );
            apply(&app, next);
            let changed = tokio::select! {
                r = snapshots.changed() => r.is_ok(),
                r = settings.changed() => r.is_ok(),
                r = waiting.changed() => r.is_ok(),
            };
            if !changed {
                return;
            }
        }
    });
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::disallowed_types,
    clippy::disallowed_macros
)]
mod tests {
    use super::*;

    #[test]
    fn every_action_round_trips_through_its_menu_id() {
        let mut all = vec![
            TrayAction::ChatWaiting,
            TrayAction::OpenDashboard,
            TrayAction::OpenChat,
            TrayAction::Refresh,
            TrayAction::ToggleNotifications,
            TrayAction::Quit,
        ];
        all.extend(ProviderKey::ALL.iter().copied().map(TrayAction::Provider));
        for action in all {
            assert_eq!(TrayAction::parse(&action.id()), Some(action), "{action:?}");
        }
        assert_eq!(TrayAction::parse("provider:99"), None);
        assert_eq!(TrayAction::parse("something"), None);
    }

    #[test]
    fn the_icon_follows_the_headline_and_unknown_is_dashed() {
        let local = crate::localtime::SystemLocalTime;
        let empty = Snapshot {
            generated_at: 0,
            providers: Vec::new(),
            headline: None,
        };
        let m = model(&empty, &Settings::defaults(), UnixSeconds(0), &local, None);
        assert_eq!(m.icon.level, Severity::Unknown);
        assert!(m.notifications);
        let waiting = model(
            &empty,
            &Settings::defaults(),
            UnixSeconds(0),
            &local,
            Some("Chat · Claude is waiting for you".into()),
        );
        assert_ne!(m, waiting, "the chat's wait changes the menu");
    }
}
