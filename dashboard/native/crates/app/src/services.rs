//! Where each page's data comes from: the live services (the usage service from
//! `jev_usage_io`) or the design's samples (`--sample`), chosen once at start.

use std::rc::Rc;
use std::sync::Arc;

use flashboard_agents::application::ports::{AgentControl, AgentSource};
use flashboard_agents::infrastructure::fixture::DesignFixture;
use flashboard_settings::application::ports::{SettingsPorts, System};
use flashboard_usage::application::ports::UsagePorts;
use flashboard_usage::infrastructure::fixture::{DesignTime, DesignUsage, Scenario};
use flashboard_usage::infrastructure::live::{LiveUsage, SystemTime};
use jev_usage_io::localtime::SystemLocalTime;
use jev_usage_io::notifier::{DesktopNotifier, NotifyRustSink};

/// Every page's ports.
pub struct Services {
    /// The agents monitor's agents.
    pub agents: Box<dyn AgentSource>,
    /// Steering them.
    pub control: Box<dyn AgentControl>,
    /// The usage service.
    pub usage: UsagePorts,
    /// Settings: the same usage service, and the app's own facts.
    pub settings: SettingsPorts,
}

/// The app's version and whether this desktop has a tray.
struct App {
    tray: Option<bool>,
}

impl System for App {
    fn version(&self) -> String {
        env!("CARGO_PKG_VERSION").to_owned()
    }

    fn tray(&self) -> Option<bool> {
        self.tray
    }
}

/// Where the desktop's tray is known: macOS and Windows always have one; a Linux desktop
/// may not, and Flashboard can't tell before it tries.
fn tray() -> Option<bool> {
    if cfg!(any(target_os = "macos", target_os = "windows")) {
        Some(true)
    } else {
        None
    }
}

/// Settings' ports over a usage service `usage` (cloned per port) and its clock.
fn settings<U>(usage: &U, time: Box<dyn flashboard_usage::application::ports::Time>, tray: Option<bool>) -> SettingsPorts
where
    U: Clone
        + flashboard_usage::application::ports::UsageFeed
        + flashboard_usage::application::ports::UsageActions
        + flashboard_usage::application::ports::UsageSettings
        + 'static,
{
    SettingsPorts {
        feed: Box::new(usage.clone()),
        settings: Rc::new(usage.clone()),
        actions: Rc::new(usage.clone()),
        time,
        system: Box::new(App { tray }),
    }
}

impl Services {
    /// The design's samples, at the design's moment, with Usage as `scenario` draws it.
    pub fn sample(scenario: Scenario) -> Self {
        let agents = DesignFixture::new();
        let usage = DesignUsage::new(scenario);
        Self {
            agents: Box::new(agents.clone()),
            control: Box::new(agents),
            // The design draws a desktop with a tray.
            settings: settings(&usage, Box::new(DesignTime), Some(true)),
            usage: UsagePorts {
                feed: Box::new(usage.clone()),
                actions: Rc::new(usage.clone()),
                history: Rc::new(usage.clone()),
                settings: Rc::new(usage),
                time: Box::new(DesignTime),
            },
        }
    }

    /// The live services on `runtime`; `None` when the usage service cannot start (no app
    /// folder, no history store).
    pub fn live(runtime: &tokio::runtime::Handle) -> Option<Self> {
        let dir = jev_usage_io::wiring::app_dir()?;
        let clock: Arc<dyn jev_usage_core::time::Clock> = Arc::new(jev_usage_io::clock::SystemClock);
        let notifier = Arc::new(DesktopNotifier::new(Arc::new(SystemLocalTime), clock, Arc::new(NotifyRustSink)));
        let started = jev_usage_io::wiring::start(&dir, notifier, runtime)?;
        // The gateway-log watch lives as long as the app.
        std::mem::forget(started.watch);
        let usage = LiveUsage::new(started.handle, runtime.clone());
        // The agents monitor has no live source yet: it shows the samples.
        let agents = DesignFixture::new();
        Some(Self {
            agents: Box::new(agents.clone()),
            control: Box::new(agents),
            settings: settings(&usage, Box::new(SystemTime), tray()),
            usage: UsagePorts {
                feed: Box::new(usage.clone()),
                actions: Rc::new(usage.clone()),
                history: Rc::new(usage.clone()),
                settings: Rc::new(usage),
                time: Box::new(SystemTime),
            },
        })
    }
}
