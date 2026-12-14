//! Turnout GPUI application shell (`domain`, `application`, `infrastructure`, `interface`).

use tokio as _;

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod interface;

/// Application title shown in the window header.
pub const APP_TITLE: &str = "Turnout";
