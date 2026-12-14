//! Turnout sessions bounded context (`domain`, `application`, `infrastructure`, `interface`).

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod interface;

pub use domain::{FolderInfo, NarrowSwitcher, SessionGroup, SessionSummary, SessionsSidebar};
pub use interface::{render_narrow_switcher, render_sessions_pane, render_terminal_presence};
