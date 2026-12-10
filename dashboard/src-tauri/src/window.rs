//! The window's lifecycle (DESIGN 9.13, 8.8): created on demand at a route, hidden to the tray
//! on close, destroyed after a while hidden, and reopened where it was.

use crate::app::{MAIN_WINDOW, PRODUCT_NAME};
use jev_usage_core::ipc::{Route, Theme};
use jev_usage_core::provider::ProviderKey;
use jev_usage_io::service::ServiceHandle;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, Runtime, WebviewUrl, WebviewWindowBuilder};

/// When the current web view was created, until its first snapshot has been served.
static CREATED_AT: Mutex<Option<std::time::Instant>> = Mutex::new(None);
/// Where the window was when it was last hidden (logical pixels).
static PLACEMENT: Mutex<Option<Placement>> = Mutex::new(None);
/// Bumped on every show and hide, so a pending destroy of an older hide does nothing.
static VISIBILITY_GEN: AtomicU64 = AtomicU64::new(0);

/// How long a hidden window keeps its web view before it is destroyed to free its memory.
const DESTROY_AFTER: Duration = Duration::from_secs(30);
/// The size of a new window (logical pixels).
const DEFAULT_SIZE: (f64, f64) = (560.0, 720.0);

/// Called by `get_snapshot`: the first call after a window was created emits `WindowReady`
/// with the milliseconds since creation (DESIGN 11.4); later calls do nothing.
pub fn first_snapshot_served() {
    let Ok(mut created) = CREATED_AT.lock() else {
        return;
    };
    if let Some(began) = created.take() {
        jev_usage_io::diag::emit(jev_usage_io::diag::DiagEvent::WindowReady {
            took_ms: u32::try_from(began.elapsed().as_millis()).unwrap_or(u32::MAX),
        });
    }
}

/// True only when `tauri-driver` launched the app for the WebDriver end-to-end test. wry gives an
/// incognito view its own ephemeral context, which cannot be automated (D16, checked in
/// T12), so that one test runs the view non-incognito inside its temp tree. Normal launches
/// never have this variable and stay incognito.
fn automation_requested() -> bool {
    automation_flag(std::env::var("TAURI_WEBVIEW_AUTOMATION").ok().as_deref())
}

/// The variable counts only when it is exactly `true` (what `tauri-driver` sets); anything
/// else, including `1`, `TRUE` or an empty value, leaves the view incognito.
pub fn automation_flag(value: Option<&str>) -> bool {
    value == Some("true")
}

/// A window's place and size, in logical pixels.
#[derive(Copy, Clone, PartialEq, Debug)]
pub struct Placement {
    /// Left edge.
    pub x: f64,
    /// Top edge.
    pub y: f64,
    /// Width.
    pub w: f64,
    /// Height.
    pub h: f64,
}

/// A monitor's area, in logical pixels.
#[derive(Copy, Clone, PartialEq, Debug)]
pub struct Area {
    /// Left edge.
    pub x: f64,
    /// Top edge.
    pub y: f64,
    /// Width.
    pub w: f64,
    /// Height.
    pub h: f64,
}

/// Where a new window goes: where it was, when that spot is still on a monitor; else centred
/// on the monitor under the pointer; else wherever the window manager puts it. Pure.
pub fn placement_for(
    remembered: Option<Placement>,
    monitors: &[Area],
    pointer_monitor: Option<Area>,
) -> Option<Placement> {
    if let Some(p) = remembered {
        let centre = (p.x + p.w / 2.0, p.y + p.h / 2.0);
        let on_screen = monitors.iter().any(|m| {
            centre.0 >= m.x && centre.0 < m.x + m.w && centre.1 >= m.y && centre.1 < m.y + m.h
        });
        if on_screen {
            return Some(p);
        }
    }
    let m = pointer_monitor?;
    let (w, h) = remembered.map_or(DEFAULT_SIZE, |p| (p.w, p.h));
    let (w, h) = (w.min(m.w), h.min(m.h));
    Some(Placement {
        x: m.x + (m.w - w) / 2.0,
        y: m.y + (m.h - h) / 2.0,
        w,
        h,
    })
}

fn provider_wire(p: ProviderKey) -> &'static str {
    match p {
        ProviderKey::Claude => "claude",
        ProviderKey::Codex => "codex",
        ProviderKey::DeepSeek => "deepseek",
        ProviderKey::Antigravity => "antigravity",
        ProviderKey::Grok => "grok",
    }
}

/// The URL fragment the UI router parses (`#view=…&provider=…&theme=…`), the same for a new
/// window and for `navigate` on an open one (UI-03). Pure.
pub fn route_fragment(route: &Route, theme: Theme) -> String {
    let view = match route {
        Route::Overview => "view=overview".to_owned(),
        Route::Chat => "view=chat".to_owned(),
        Route::Settings => "view=settings".to_owned(),
        Route::Provider { provider } => {
            format!("view=provider&provider={}", provider_wire(*provider))
        }
    };
    let theme = match theme {
        Theme::System => "system",
        Theme::Light => "light",
        Theme::Dark => "dark",
    };
    format!("#{view}&theme={theme}")
}

fn service<R: Runtime>(app: &AppHandle<R>) -> Option<tauri::State<'_, ServiceHandle>> {
    app.try_state::<ServiceHandle>()
}

fn logical_area(m: &tauri::Monitor) -> Area {
    let scale = m.scale_factor();
    let pos = m.position().to_logical::<f64>(scale);
    let size = m.size().to_logical::<f64>(scale);
    Area {
        x: pos.x,
        y: pos.y,
        w: size.width,
        h: size.height,
    }
}

fn new_window_placement<R: Runtime>(app: &AppHandle<R>) -> Option<Placement> {
    let remembered = PLACEMENT.lock().ok().and_then(|p| *p);
    let monitors: Vec<Area> = app
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(logical_area)
        .collect();
    let pointer = app
        .cursor_position()
        .ok()
        .and_then(|p| app.monitor_from_point(p.x, p.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten())
        .map(|m| logical_area(&m));
    placement_for(remembered, &monitors, pointer)
}

/// The window is on screen now: poll at the visible cadence and resend what it may have
/// missed while hidden (F04, F14).
fn shown<R: Runtime>(app: &AppHandle<R>) {
    VISIBILITY_GEN.fetch_add(1, Ordering::SeqCst);
    if let Some(svc) = service(app) {
        svc.set_visible(true);
    }
    crate::events::resync(app);
}

/// Creates the window at `route` (URL fragment: view, provider, theme; incognito; zoom;
/// drag-and-drop handler off), or shows the existing one and sends it `navigate`.
pub fn open<R: Runtime>(app: &AppHandle<R>, route: Route) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        let _ = window.emit(crate::events::EVENT_NAVIGATE, route);
        shown(app);
        return;
    }
    create(app, &route);
}

/// Shows the window on the view it was on (Overview for a new one): "Open dashboard".
pub fn show<R: Runtime>(app: &AppHandle<R>) {
    match app.get_webview_window(MAIN_WINDOW) {
        Some(window) => {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
            shown(app);
        }
        None => create(app, &Route::Overview),
    }
}

/// Shows a hidden window, hides a shown one (a click on the tray icon, where the host
/// delivers clicks).
pub fn toggle<R: Runtime>(app: &AppHandle<R>) {
    let visible = app
        .get_webview_window(MAIN_WINDOW)
        .is_some_and(|w| w.is_visible().unwrap_or(false));
    if visible {
        hide_to_tray(app);
    } else {
        show(app);
    }
}

fn create<R: Runtime>(app: &AppHandle<R>, route: &Route) {
    if let Ok(mut created) = CREATED_AT.lock() {
        *created = Some(std::time::Instant::now());
    }
    let settings = service(app).map(|s| s.settings());
    let theme = settings.as_ref().map_or(Theme::System, |s| s.theme);
    let fragment = route_fragment(route, theme);
    let url = WebviewUrl::App(format!("index.html{fragment}").into());
    let mut builder = WebviewWindowBuilder::new(app, MAIN_WINDOW, url)
        .title(PRODUCT_NAME)
        .inner_size(DEFAULT_SIZE.0, DEFAULT_SIZE.1)
        .min_inner_size(320.0, 400.0)
        .incognito(!automation_requested())
        .disable_drag_drop_handler();
    if let Some(p) = new_window_placement(app) {
        builder = builder.position(p.x, p.y).inner_size(p.w, p.h);
    }
    let _ = builder.build();
    if let Some(settings) = settings {
        apply_zoom(app, settings.zoom_pct);
    }
    shown(app);
}

/// Applies the zoom setting (100 to 200 %) to the whole web view (DESIGN 9.10, 8.8).
pub fn apply_zoom<R: Runtime>(app: &AppHandle<R>, zoom_pct: u16) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.set_zoom(f64::from(zoom_pct) / 100.0);
    }
}

/// Remembers where the window is, so it reopens there (UI-26).
pub fn remember_size<R: Runtime>(app: &AppHandle<R>) {
    let Some(window) = app.get_webview_window(MAIN_WINDOW) else {
        return;
    };
    let scale = window.scale_factor().unwrap_or(1.0);
    let (Ok(pos), Ok(size)) = (window.outer_position(), window.inner_size()) else {
        return;
    };
    let pos = pos.to_logical::<f64>(scale);
    let size = size.to_logical::<f64>(scale);
    if let Ok(mut placement) = PLACEMENT.lock() {
        *placement = Some(Placement {
            x: pos.x,
            y: pos.y,
            w: size.width,
            h: size.height,
        });
    }
}

/// Hides the window to the tray: the service polls at the hidden cadence, and the web view is
/// destroyed after [`DESTROY_AFTER`] unless it is shown again first.
pub fn hide_to_tray<R: Runtime>(app: &AppHandle<R>) {
    let Some(window) = app.get_webview_window(MAIN_WINDOW) else {
        return;
    };
    // A full-screen window lives in its own Space: hiding it there leaves a black screen with
    // only the menu bar. Leave full screen first (macOS animates it), then hide.
    if window.is_fullscreen().unwrap_or(false) {
        let _ = window.set_fullscreen(false);
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let began = std::time::Instant::now();
            while began.elapsed() < LEAVE_FULLSCREEN_WAIT {
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                let out = app
                    .get_webview_window(MAIN_WINDOW)
                    .is_none_or(|w| !w.is_fullscreen().unwrap_or(false));
                if out {
                    break;
                }
            }
            hide_to_tray_now(&app);
        });
        return;
    }
    hide_to_tray_now(app);
}

/// How long to wait for a full-screen window to finish leaving full screen before hiding it.
const LEAVE_FULLSCREEN_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

fn hide_to_tray_now<R: Runtime>(app: &AppHandle<R>) {
    let Some(window) = app.get_webview_window(MAIN_WINDOW) else {
        return;
    };
    remember_size(app);
    let _ = window.hide();
    if let Some(svc) = service(app) {
        svc.set_visible(false);
    }
    let generation = VISIBILITY_GEN.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(DESTROY_AFTER).await;
        if VISIBILITY_GEN.load(Ordering::SeqCst) != generation {
            return;
        }
        if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
            if !window.is_visible().unwrap_or(true) {
                let _ = window.destroy();
            }
        }
    });
}

/// The window's close button: with "Keep running in the tray" on and a tray host present,
/// hide to the tray (saying so once); otherwise quit, asking first when a turn runs.
pub fn close_requested<R: Runtime>(app: &AppHandle<R>, host: &dyn crate::bus::TrayHost) {
    let settings = service(app).map(|s| s.settings());
    let to_tray = settings.as_ref().is_some_and(|s| s.close_to_tray)
        && crate::tray::installed(app)
        && host.present();
    if !to_tray {
        request_quit(app);
        return;
    }
    hide_to_tray(app);
    if settings.is_some_and(|s| !s.close_hint_seen) {
        crate::notifier::still_running_hint();
        if let Some(svc) = service(app) {
            let svc = svc.inner().clone();
            tauri::async_runtime::spawn(async move {
                let patch = jev_usage_core::ipc::SettingsPatch {
                    close_hint_seen: Some(true),
                    ..jev_usage_core::ipc::SettingsPatch::default()
                };
                let _ = svc.update_settings(patch).await;
            });
        }
    }
}

/// Quit (the tray's Quit, or closing without a tray): at once when no turn runs; while one
/// runs, the window opens on Chat with the quit confirmation (`quit_requested`), and the UI
/// calls `app_quit` once the person says "Stop and quit".
pub fn request_quit<R: Runtime>(app: &AppHandle<R>) {
    let busy = app
        .try_state::<jev_chat_io::service::ChatServiceHandle>()
        .is_some_and(|chat| chat.busy());
    if !busy {
        app.exit(0);
        return;
    }
    open(app, Route::Chat);
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.emit(crate::events::EVENT_QUIT_REQUESTED, ());
    }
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
    fn the_fragment_is_what_the_ui_router_parses() {
        assert_eq!(
            route_fragment(&Route::Chat, Theme::Dark),
            "#view=chat&theme=dark"
        );
        assert_eq!(
            route_fragment(
                &Route::Provider {
                    provider: ProviderKey::Codex
                },
                Theme::System
            ),
            "#view=provider&provider=codex&theme=system"
        );
        assert_eq!(
            route_fragment(&Route::Overview, Theme::Light),
            "#view=overview&theme=light"
        );
        assert_eq!(
            route_fragment(&Route::Settings, Theme::Light),
            "#view=settings&theme=light"
        );
    }

    const LEFT: Area = Area {
        x: 0.0,
        y: 0.0,
        w: 1920.0,
        h: 1080.0,
    };
    const RIGHT: Area = Area {
        x: 1920.0,
        y: 0.0,
        w: 2560.0,
        h: 1440.0,
    };

    #[test]
    fn a_window_reopens_where_it_was_while_that_monitor_is_there() {
        let was = Placement {
            x: 2400.0,
            y: 100.0,
            w: 600.0,
            h: 800.0,
        };
        assert_eq!(placement_for(Some(was), &[LEFT, RIGHT], Some(LEFT)), Some(was));
    }

    #[test]
    fn a_window_whose_monitor_is_gone_is_centred_under_the_pointer() {
        let was = Placement {
            x: 2400.0,
            y: 100.0,
            w: 600.0,
            h: 800.0,
        };
        let p = placement_for(Some(was), &[LEFT], Some(LEFT)).unwrap();
        assert_eq!((p.x, p.y, p.w, p.h), (660.0, 140.0, 600.0, 800.0));
        let fresh = placement_for(None, &[LEFT, RIGHT], Some(RIGHT)).unwrap();
        assert_eq!((fresh.x, fresh.y), (1920.0 + 1000.0, 360.0));
        assert_eq!(placement_for(None, &[], None), None);
    }
}
