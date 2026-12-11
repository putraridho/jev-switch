//! Flashboard's terminal dock: one terminal panel per session, a shell per tab in the session's
//! folder (its worktree when it has one), drawn under the conversation. The pseudo-terminal
//! (`portable-pty`) and the screen its output draws (`vt100`) are adapters; the tabs, the way
//! ANSI colours fold into the palette, the keys sent to the shell and every sentence the panel
//! says are domain.
//!
//! Layers follow `docs/architecture/DDD.md`: `domain` is pure, `application` holds the ports,
//! `infrastructure` the pseudo-terminal and the design's samples, `interface` the GPUI view.

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod interface;
