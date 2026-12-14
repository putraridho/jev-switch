//! Turnout details and review-changes bounded context (`domain`, `application`, `infrastructure`, `interface`).

use gpui as _;
use jev_usage_core as _;
use turnout_kit as _;

/// Application ports and use cases.
pub mod application {}
/// Pure usage meter, worker summary and unified diff domain models.
pub mod domain {}
/// Live `jev-usage-core` mapper and design fixtures.
pub mod infrastructure {}
/// GPUI details rail and review-changes diff views.
pub mod interface {}
