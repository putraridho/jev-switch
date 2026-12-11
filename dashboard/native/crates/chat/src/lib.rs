//! Flashboard's Chat: the conversation with the agents at every width, the composer and its
//! attachments, the sessions drawer, approvals, rich replies and the 3D routing scene.
//!
//! Layers follow `docs/architecture/DDD.md`: `domain` is pure, `application` holds the use
//! cases and their ports, `infrastructure` the adapters (the design's samples first),
//! `interface` the GPUI views. Each interface component takes its own view model, so the
//! pieces can be built side by side and composed by `interface::screen`.

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod interface;
