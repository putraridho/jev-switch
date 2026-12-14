//! Turnout GPUI application shell.

use gpui as _;
use gpui_platform as _;
use jev_chat_core as _;
use jev_chat_io as _;
use jev_usage_core as _;
use jev_usage_io as _;
use png as _;
use tokio as _;
use turnout_conversation as _;
use turnout_details as _;
use turnout_kit as _;
use turnout_sessions as _;
use turnout_settings as _;

/// Application title shown in the window header.
pub const APP_TITLE: &str = "Turnout";
