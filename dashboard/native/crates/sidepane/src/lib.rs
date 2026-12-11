//! Flashboard's side pane: one pane in the rail's place with two tabs. Preview is the app the
//! session is building, in a browser Claude and you use one at a time, with a log of what
//! happened on the page. Files is the session's folder (its worktree when it has one): a tree
//! with the files changed in this session first, and an editor that marks Claude's lines,
//! refuses edits while a turn writes the file, and merges by line when Claude wrote a file you
//! had unsaved edits in.
//!
//! Layers follow `docs/architecture/DDD.md`: `domain` is pure, `application` holds the ports
//! (the page, the folder), `infrastructure` the disk and the design's samples, `interface` the
//! GPUI views.

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod interface;
