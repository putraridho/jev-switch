//! Flashboard's Changes: review everything a session's branch changed against its base, then
//! create the pull request. The sheet, the Branch block in Chat's rail and the "Changes" link in
//! an agent's peek meta line all read one model of the branch.
//!
//! Layers follow `docs/architecture/DDD.md`: `domain` is pure (git's text formats are read from
//! `&str`, every sentence the user reads is built here), `application` holds the ports and
//! use cases, `infrastructure` the git adapter and the design's samples, `interface` the GPUI
//! views. Flashboard only reads git: it never stages, unstages or commits.

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod interface;
