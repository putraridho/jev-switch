//! Flashboard's scheduled tasks (gap list P2 #19): a prompt that runs on a schedule, such as a
//! nightly dependency update or a morning triage. Each run is a Chat session in its own
//! worktree, so a run never touches your folder; you read, reply to and merge it like any other.
//!
//! Layers follow `docs/architecture/DDD.md`: `domain` (tasks, schedules in local time, runs and
//! the rules that decide when a run starts, pure), `application` (the scheduler and its ports),
//! `infrastructure` (the saved tasks, the clock, the runner over a chat service, and the
//! design's sample) and `interface` (the Scheduled page, its entry and the new-task sheet,
//! drawn from the Waffle frames on the "Flashboard · Scheduled tasks" canvas).

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod interface;
