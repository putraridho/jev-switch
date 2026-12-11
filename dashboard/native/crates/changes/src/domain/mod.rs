//! The model of a branch under review: its status, its commits, its files and their diffs, the
//! scopes the sheet looks at, the viewed marks and the words the user reads.

pub mod branch;
pub mod changes;
pub mod comments;
pub mod commit;
pub mod diff;
pub mod numstat;
pub mod pull;
pub mod remote;
pub mod repos;
pub mod scope;
pub mod status;
pub mod viewed;
pub mod words;
pub mod worktree;
