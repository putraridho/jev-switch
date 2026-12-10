//! Where each page's data comes from: the live services (the usage service from
//! `jev_usage_io`) or the design's samples (`--sample`), chosen once at start.

use std::rc::Rc;
use std::sync::Arc;

use flashboard_agents::application::ports::{AgentControl, AgentSource};
use flashboard_agents::infrastructure::fixture::DesignFixture;
use flashboard_usage::application::ports::{Time, UsageActions, UsageFeed};
use flashboard_usage::infrastructure::fixture::{DesignTime, DesignUsage};
use flashboard_usage::infrastructure::live::{LiveUsage, SystemTime};
use jev_usage_io::localtime::SystemLocalTime;
use jev_usage_io::notifier::{DesktopNotifier, NotifyRustSink};

/// Every page's ports.
pub struct Services {
    /// The agents monitor's agents.
    pub agents: Box<dyn AgentSource>,
    /// Steering them.
    pub control: Box<dyn AgentControl>,
    /// The usage read model.
    pub usage: Box<dyn UsageFeed>,
    /// Refreshing it.
    pub usage_actions: Rc<dyn UsageActions>,
    /// The clock the pages tell time by.
    pub time: Box<dyn Time>,
}

impl Services {
    /// The design's samples, at the design's moment.
    pub fn sample() -> Self {
        let agents = DesignFixture::new();
        let usage = DesignUsage::new();
        Self {
            agents: Box::new(agents.clone()),
            control: Box::new(agents),
            usage: Box::new(usage.clone()),
            usage_actions: Rc::new(usage),
            time: Box::new(DesignTime),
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
            usage: Box::new(usage.clone()),
            usage_actions: Rc::new(usage),
            time: Box::new(SystemTime),
        })
    }
}
