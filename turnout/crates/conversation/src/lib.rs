//! Turnout conversation bounded context (`domain`, `application`, `infrastructure`, `interface`).

use gpui as _;
use jev_chat_core as _;
use turnout_kit as _;

/// Application ports and use cases.
pub mod application {}
/// Pure turn, step, log, composer, attachment, menu and state domain models.
pub mod domain {}
/// Live `jev-chat-core` mapper and design fixtures.
pub mod infrastructure {}
/// GPUI conversation, composer, attachment preview and menu views.
pub mod interface {}
