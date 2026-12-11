//! Where each page's data comes from: the live services (the usage service from
//! `jev_usage_io`) or the design's samples (`--sample`), chosen once at start.

use std::rc::Rc;
use std::sync::Arc;

use changes::application::ports::SessionLabel;
use changes::infrastructure::{fixture as changes_fixture, live as changes_live};
use changes::interface::sheet::OpenChanges;
use flashboard_agents::application::ports::{AgentControl, AgentSource};
use flashboard_agents::interface::screen::ChangesFor;
use flashboard_agents::infrastructure::fixture::DesignFixture;
use flashboard_agents::infrastructure::live::{LiveAgents, ServiceChats};
use flashboard_chat::application::ports::ChatPorts;
use flashboard_chat::infrastructure::fixture::{ChatScenario, DesignChat};
use flashboard_chat::infrastructure::live::LiveChat;
use flashboard_settings::application::ports::{SettingsPorts, System};
use flashboard_settings::infrastructure::updates_live::{LiveStorage, LiveUpdates};
use flashboard_usage::application::ports::UsagePorts;
use flashboard_usage::infrastructure::fixture::{DesignTime, DesignUsage, Scenario};
use flashboard_usage::infrastructure::live::{LiveUsage, SystemTime};
use jev_usage_io::localtime::SystemLocalTime;
use jev_usage_io::notifier::{DesktopNotifier, NotifyRustSink};

/// The folder the design's Chat frames work in.
const DESIGN_FOLDER: &str = "~/src/jev-switch";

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
    /// The tray, the tray window and the close button: the same usage service.
    pub tray: crate::tray::TrayPorts,
    /// Chat's conversation, sessions and room.
    pub chat: ChatPorts,
    /// The session's working folder, for Chat's Branch block and the Changes sheet.
    pub changes: changes::application::ports::ChangesPorts,
    /// Where each agent's branch is read, for the peek's Changes link.
    pub agent_changes: ChangesFor,
    /// A Changes sheet to open with the first window (`--changes`).
    pub first_sheet: Option<OpenChanges>,
    /// Scheduled tasks: where they are kept, the clock, and the runner.
    pub schedule: flashboard_schedule::application::scheduler::SchedulePorts,
    /// Phone answers, when the app runs live (the design's samples have none).
    pub phone: Option<crate::phone::Phone>,
}

/// The app's version and whether this desktop has a tray.
struct App {
    tray: Option<bool>,
    /// Reads Chat's folder as it is now: the folder the Workspace pages apply to.
    folder_of: Arc<dyn Fn() -> std::path::PathBuf + Send + Sync>,
}

impl System for App {
    fn version(&self) -> String {
        env!("CARGO_PKG_VERSION").to_owned()
    }

    fn tray(&self) -> Option<bool> {
        self.tray
    }

    fn folder(&self) -> Option<String> {
        let dir = (self.folder_of)();
        Some(flashboard_settings::domain::folder::tilde(&dir.to_string_lossy(), std::env::var("HOME").ok().as_deref()))
    }
}

/// The setup sheet over this machine: its commands run as processes, its key goes in the env
/// file (a desktop with no home keeps the key in memory only, and says nothing is saved).
fn live_setup() -> flashboard_settings::application::setup::SetupPorts {
    use flashboard_settings::infrastructure::setup_live::{EnvFileKeys, ProcessCommands};
    match EnvFileKeys::system() {
        Some(keys) => flashboard_settings::application::setup::SetupPorts { commands: Arc::new(ProcessCommands), keys: Arc::new(keys) },
        None => flashboard_settings::infrastructure::fixture::DesignSetup::ports(),
    }
}

/// Scheduled tasks on this machine: kept in `scheduled.json` in the app folder, each run a
/// chat service of its own with its worktree where Chat makes them.
fn live_schedule(dir: &std::path::Path, runtime: &tokio::runtime::Handle) -> flashboard_schedule::application::scheduler::SchedulePorts {
    use flashboard_schedule::infrastructure::{clock, runner::LiveRunner, store::JsonTasks};
    flashboard_schedule::application::scheduler::SchedulePorts {
        store: Rc::new(JsonTasks::in_dir(dir)),
        clock: Rc::new(clock::SystemClock),
        folders: Rc::new(clock::DiskFolders),
        runner: Rc::new(LiveRunner::new(runtime.clone(), flashboard_chat::infrastructure::live::worktree_root())),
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

/// About's ports: looking for a newer release, and how big the history is.
type About = (Arc<dyn flashboard_settings::application::updates::Updates>, Arc<dyn flashboard_settings::application::updates::Storage>);

/// Settings' ports over a usage service `usage` (cloned per port) and its clock.
fn settings<U>(usage: &U, time: Box<dyn flashboard_usage::application::ports::Time>, system: Box<dyn System>, workspace: flashboard_settings::application::workspace::WorkspacePorts, setup: flashboard_settings::application::setup::SetupPorts, about: About, phones: Rc<dyn flashboard_settings::application::phone::Phones>) -> SettingsPorts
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
        system,
        workspace,
        setup,
        updates: about.0,
        storage: about.1,
        phones,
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
            tray: crate::tray::TrayPorts::over(&usage, Box::new(DesignTime), Box::new(crate::tray::Steady)),
            chat: DesignChat::new(ChatScenario::default()).ports(),
            changes: changes_fixture::ports(changes_fixture::Sample::Rail, DESIGN_FOLDER),
            agent_changes: Box::new(|agent| changes_fixture::agent_ports(&agent.repo, &agent.title, &agent.provider)),
            first_sheet: None,
            schedule: flashboard_schedule::infrastructure::fixture::ports(),
            // The design draws a desktop with a tray.
            settings: settings(&usage, Box::new(DesignTime), Box::new(flashboard_settings::infrastructure::fixture::DesignSystem), flashboard_settings::application::workspace::WorkspacePorts::of(flashboard_settings::infrastructure::fixture::DesignWorkspace::new()), flashboard_settings::infrastructure::fixture::DesignSetup::ports(), flashboard_settings::infrastructure::fixture::DesignAbout::ports(), Rc::new(flashboard_settings::infrastructure::fixture::DesignPhones::new())),
            phone: None,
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
        let service = started.handle.clone();
        let usage = LiveUsage::new(started.handle, runtime.clone());
        // jev-code's turns and workers, followed in its state folder. Desktop chats join when
        // the app runs a chat service: pass it here as `ServiceChats::new(handle, runtime)`.
        // Chat has no live session yet, so its Branch block reads the folder the app runs in.
        let folder = std::env::current_dir().unwrap_or_else(|_| ".".into());
        let name = folder.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let folder_of = folder.clone();
        let session = SessionLabel { title: "Chat".to_owned(), provider: "Claude".to_owned() };
        // One chat service: Chat drives it, and the agents monitor follows the same chats.
        let (chat, chat_service) = LiveChat::start(runtime, Some(&dir), Some(started.signal), Rc::new(usage.clone()));
        let chat_folder = chat.folder_reader();
        // Quitting stops the chat's turns and the service.
        crate::exit::arm(runtime.clone(), service.clone(), chat_service.clone());
        let agents = LiveAgents::start(jev_usage_io::engine_bridge::state_dir(), Some(Arc::new(ServiceChats::new(chat_service, runtime.clone()))));
        // Phone answers keep their paired phones beside the settings; the server starts only
        // when the switch is on.
        let (answers, feed) = remote::interface::phones::PhoneAnswers::new(&dir, runtime.clone());
        Some(Self {
            agents: Box::new(agents.clone()),
            control: Box::new(agents),
            tray: crate::tray::TrayPorts::over(&usage, Box::new(SystemTime), Box::new(service.clone())),
            chat: chat.ports(),
            changes: changes_live::ports(&folder, session.clone()),
            agent_changes: Box::new(move |agent| (agent.repo == name).then(|| changes_live::ports(&folder_of, SessionLabel { title: agent.title.clone(), provider: agent.provider.clone() }))),
            first_sheet: None,
            schedule: live_schedule(&dir, runtime),
            settings: settings(&usage, Box::new(SystemTime), Box::new(App { tray: tray(), folder_of: Arc::clone(&chat_folder) }), flashboard_settings::application::workspace::WorkspacePorts::of(flashboard_settings::infrastructure::chat_workspace::ChatWorkspace::of_chat(chat_folder)), live_setup(), (Arc::new(LiveUpdates::new(runtime.clone())), Arc::new(LiveStorage::new(service, runtime.clone()))), Rc::new(answers.clone())),
            phone: Some(crate::phone::Phone { answers, feed }),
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
