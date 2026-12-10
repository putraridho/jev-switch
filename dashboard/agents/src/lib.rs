#![forbid(unsafe_code)]
//! Flashboard's agents monitor: every running agent at once, in a native GPUI window.
//!
//! Layers follow `docs/architecture/DDD.md`: `domain` (agents and board rules, pure),
//! `application` (the monitor's actions and its ports), `infrastructure` (adapters) and
//! `interface` (the GPUI window, drawn from the Waffle design).

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod interface;
