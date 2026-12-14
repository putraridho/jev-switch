//! Turnout first-run and Settings bounded context (`domain`, `application`, `infrastructure`, `interface`).

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod interface;

pub use domain::{FirstRunModel, ReleaseEntry, SettingsSection, SettingsWindowModel};
pub use interface::{render_first_run_window, render_settings_window};
