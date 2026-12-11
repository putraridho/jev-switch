//! The ports Settings uses. The settings, the snapshot, refreshing and the clock are the usage
//! service's own ports (`flashboard_usage::application::ports`); this adds the app's own facts:
//! its version, whether this desktop has a tray, and the folder the Workspace pages apply to.

use std::rc::Rc;

use flashboard_usage::application::ports::{Time, UsageActions, UsageFeed, UsageSettings};

/// Facts about the app and this system.
pub trait System {
    /// Flashboard's version ("0.5.11").
    fn version(&self) -> String;

    /// Whether this desktop shows a tray; `None` when that can't be told.
    fn tray(&self) -> Option<bool>;

    /// The folder the Workspace pages apply to, as the user reads it (`~/src/jev-switch`,
    /// see `domain::folder::tilde`); `None` when there is none, and the line is left out.
    fn folder(&self) -> Option<String> {
        None
    }

    /// Whether this is the design's fixed moment (the samples): its frames of Limits &
    /// alerts and Appearance show the "Saved" tag, which a real run shows only after a change.
    fn design_moment(&self) -> bool {
        false
    }
}

/// Every port Settings uses, handed over together.
pub struct SettingsPorts {
    /// The snapshot and the settings.
    pub feed: Box<dyn UsageFeed>,
    /// Changing a setting.
    pub settings: Rc<dyn UsageSettings>,
    /// Checking the providers again.
    pub actions: Rc<dyn UsageActions>,
    /// The clock.
    pub time: Box<dyn Time>,
    /// The app and this system.
    pub system: Box<dyn System>,
    /// Chat's folder's MCP servers, skills and permission rules.
    pub workspace: crate::application::workspace::WorkspacePorts,
    /// Running the provider setup sheet's install and sign-in, and keeping its key.
    pub setup: crate::application::setup::SetupPorts,
    /// Looking for a newer release and installing it (About).
    pub updates: std::sync::Arc<dyn crate::application::updates::Updates>,
    /// How big the history is (About).
    pub storage: std::sync::Arc<dyn crate::application::updates::Storage>,
    /// The phone server, pairing and the paired phones (Phone).
    pub phones: Rc<dyn crate::application::phone::Phones>,
}
