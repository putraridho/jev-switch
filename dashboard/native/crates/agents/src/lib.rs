//! Flashboard's agents monitor: every running agent at once. Its views are the Chat page's
//! rail and peek and the Agents page's board; the window around them is `flashboard-native`.
//!
//! Layers follow `docs/architecture/DDD.md`: `domain` (agents and board rules, pure),
//! `application` (the monitor's actions and its ports), `infrastructure` (adapters) and
//! `interface` (the GPUI views, drawn from the Waffle design).

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod interface;
