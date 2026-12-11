//! The tray (DESIGN 9.11, "Tray, close-to-tray and notifications"): the Flashboard mark in
//! the menu bar or notification area, a menu with every provider's numbers at a glance and
//! the app's rows, and the tray window (360 × 480) a click on the icon opens. The menu
//! follows the usage service and the chat's wait, and is rebuilt only when what it shows
//! changes; the native icon runs on the library's own thread on Linux, and its events reach
//! the UI thread through a channel.

pub mod badge;
pub mod glance;
pub mod host;
pub mod menu;
pub mod native;
pub mod quit;
pub mod window;

use std::rc::Rc;
use std::time::Duration;

use flashboard_usage::application::ports::{Time, UsageActions, UsageFeed, UsageSettings};
use gpui::{App, Global};
use jev_chat_core::waiting::WaitingNote;
use jev_usage_core::ipc::SettingsPatch;
use tokio::sync::watch;

use menu::TrayModel;
use native::{NativeTray, TrayEvent, TrayUnavailable};

/// The usage service as the tray, the tray window and the window's close button see it.
pub struct TrayPorts {
    /// The read model.
    pub feed: Box<dyn UsageFeed>,
    /// "Refresh now".
    pub actions: Rc<dyn UsageActions>,
    /// The Notifications checkbox and the close hint.
    pub settings: Rc<dyn UsageSettings>,
    /// The clock.
    pub time: Box<dyn Time>,
    /// How often the service polls.
    pub cadence: Box<dyn Cadence>,
}

/// The service's polling cadence follows whether a window is on screen (F04).
pub trait Cadence {
    /// A window was shown (`true`) or the last one went away (`false`).
    fn window_shown(&self, shown: bool);
}

/// A cadence that never changes (the design's samples).
#[derive(Clone, Copy, Debug, Default)]
pub struct Steady;

impl Cadence for Steady {
    fn window_shown(&self, _: bool) {}
}

impl TrayPorts {
    /// Saves `patch`; the answer is not awaited by anyone (the feed reports the change).
    pub fn save(&self, patch: SettingsPatch, cx: &App) {
        let saving = self.settings.update(patch);
        cx.background_executor().spawn(async move {
            let _ = saving.await;
        })
        .detach();
    }

    /// The menu as the service and the chat's wait stand now.
    fn model(&self, waiting: Option<&WaitingNote>) -> TrayModel {
        let settings = self.feed.settings();
        menu::model(
            self.feed.snapshot().as_ref(),
            &settings,
            self.time.now().seconds(),
            self.time.local(),
            waiting.map(|note| note.headline.clone()),
        )
    }
}

/// The installed tray icon, and whether a host showed it when last asked.
struct Installed {
    tray: NativeTray,
    host: bool,
}

impl Global for Installed {}

/// How often a Linux desktop is asked whether a tray host is there.
const HOST_CHECK: Duration = Duration::from_secs(30);

/// Whether the tray icon is installed.
pub fn installed(cx: &App) -> bool {
    cx.has_global::<Installed>()
}

/// Whether the installed icon is on screen: always on macOS and Windows; on Linux while a
/// StatusNotifier host is registered (asked every half minute, off the UI thread). Closing
/// the window hides to the tray only then.
pub fn host_seen(cx: &App) -> bool {
    cx.try_global::<Installed>().is_some_and(|installed| installed.host)
}

impl Cadence for jev_usage_io::service::ServiceHandle {
    fn window_shown(&self, shown: bool) {
        self.set_visible(shown);
    }
}

impl TrayPorts {
    /// The ports over one usage service `usage` (cloned per port).
    pub fn over<U>(usage: &U, time: Box<dyn Time>, cadence: Box<dyn Cadence>) -> Self
    where
        U: Clone + UsageFeed + UsageActions + UsageSettings + 'static,
    {
        Self {
            feed: Box::new(usage.clone()),
            actions: Rc::new(usage.clone()),
            settings: Rc::new(usage.clone()),
            time,
            cadence,
        }
    }
}

/// Installs the icon and its menu over `ports`, with the chat's wait from `waiting`; every
/// click and pick goes to `on_event` on the UI thread. Call once the event loop runs.
pub fn install(
    cx: &mut App,
    ports: Rc<TrayPorts>,
    mut waiting: watch::Receiver<Option<WaitingNote>>,
    on_event: impl Fn(TrayEvent, &mut App) + 'static,
) -> Result<(), TrayUnavailable> {
    let (events, mut received) = tokio::sync::mpsc::unbounded_channel();
    let first = ports.model(waiting.borrow().as_ref());
    let tray = NativeTray::install(first, events)?;
    cx.set_global(Installed { tray, host: true });
    if cfg!(target_os = "linux") {
        cx.spawn(async move |cx| loop {
            let seen = cx.background_executor().spawn(async { host::present().unwrap_or(true) }).await;
            cx.update(|cx| cx.global_mut::<Installed>().host = seen);
            cx.background_executor().timer(HOST_CHECK).await;
        })
        .detach();
    }
    cx.spawn(async move |cx| {
        while let Some(event) = received.recv().await {
            cx.update(|cx| on_event(event, cx));
        }
    })
    .detach();
    // The menu follows the service and the chat; `apply` drops a model equal to the last.
    cx.spawn(async move |cx| loop {
        let next = ports.model(waiting.borrow_and_update().as_ref());
        cx.update(|cx| {
            if installed(cx) {
                cx.global_mut::<Installed>().tray.apply(next);
            }
        });
        let changed = ports.feed.changed();
        let more = tokio::select! {
            more = changed => more,
            more = waiting.changed() => more.is_ok(),
        };
        if !more {
            return;
        }
    })
    .detach();
    Ok(())
}
