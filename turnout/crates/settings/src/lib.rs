//! Turnout first-run and Settings bounded context (`domain`, `application`, `infrastructure`, `interface`).

use gpui as _;
use turnout_kit as _;

/// Application changelog parser and settings ports.
pub mod application {}
/// Pure first-run setup and Settings domain models.
pub mod domain {}
/// Design fixtures and changelog adapter.
pub mod infrastructure {}
/// GPUI first-run window and Settings window views.
pub mod interface {}
