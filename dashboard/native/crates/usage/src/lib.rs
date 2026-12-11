//! Flashboard's Usage page: Claude's and Codex's plan windows as waffle meters, then the
//! other providers (balances, notices, no-source), in every state the usage service reports.
//!
//! Layers follow `docs/architecture/DDD.md`. The read model is the usage service's
//! `Snapshot` (`jev-usage-core`, the same one the tray uses); `domain` turns it into what the
//! page shows (where each provider sits, the waffle's cells, every sentence), pure and with
//! time passed in; `application` holds the ports; `infrastructure` the live service and the
//! design fixture; `interface` the GPUI views.

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod interface;
