//! Turnout sessions bounded context (`domain`, `application`, `infrastructure`, `interface`).

use gpui as _;
use jev_chat_core as _;
use turnout_kit as _;

/// Application ports and use cases.
pub mod application {}
/// Pure session summary, group and folder domain types.
pub mod domain {}
/// Live `jev-chat-core` mapper and design fixtures.
pub mod infrastructure {}
/// GPUI sessions rail, narrow switcher and terminal presence views.
pub mod interface {}
