//! Flashboard's Settings (Settings v3): four groups of pages (Usage, App, Workspace, About)
//! on the desk tone, each page a column of paper panels, at every width (a left nav from
//! wide up, a page picker at medium, an index that drills in at compact).
//!
//! Layers follow `docs/architecture/DDD.md`. The settings themselves are the usage service's
//! (`jev_usage_core::settings`); `domain` holds the pages, the layout per width, the marks'
//! rules and every sentence, pure; `application` the ports; `interface` the GPUI views.

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod interface;
