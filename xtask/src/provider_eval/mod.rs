//! Measure the provider routing table from data instead of guessing.
//!
//! Replays graded prompts from the lunagraph training run on each provider, grades the answers
//! blind and compares quality per task type. Run it as `cargo xtask provider-eval <subcommand>`:
//! `plan`, `run`, `grade`, `report` and `audit` (see the `cli` module). The modules mirror the
//! responsibilities of the old Python package.

pub mod answers;
pub mod argparse;
pub mod audit_report;
pub mod cli;
pub mod config;
pub mod data;
pub mod grading;
pub mod helpers;
pub mod plan;
pub mod prompts;
pub mod pyjson;
pub mod pynum;
pub mod pyrandom;
pub mod report;
pub mod stats;

#[cfg(test)]
pub mod testutil;
#[cfg(test)]
mod tests;

/// Entry point of `cargo xtask provider-eval`.
pub fn main(args: &[String]) -> anyhow::Result<i32> {
    cli::main(args)
}
