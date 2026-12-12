//! The delegate_mcp process: command line, stdin reader, one task per request and a single
//! writer task, so concurrent calls never interleave their output lines.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{mpsc, OnceCell};
use tokio::task::JoinSet;

use super::json_rpc::{handle, Server};
use super::lazy_delegator::{Lazy, PolicyFor};
use crate::infrastructure::stale_configs::{config_owner_alive, remove_stale_delegate_configs};
use crate::infrastructure::worker_file::has_leftovers;
use jev_shared::infrastructure::jsonl_log as log;
use jev_shared::ProviderId;

/// What the command line says.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Args {
    pub(super) dir: Option<PathBuf>,
    pub(super) planner: String,
    /// Models no worker may use: what the person ruled out for the planner's turn.
    pub(super) avoid: HashSet<(ProviderId, String)>,
    /// The conversation the planner belongs to (its saved session's key).
    pub(super) conversation: Option<String>,
}

const USAGE: &str = "usage: delegate_mcp [--dir <dir>] [--planner <provider:model>] [--avoid <provider:model>,...] [--conversation <key>]";

/// `--dir`, `--planner`, `--avoid` and `--conversation` from the command line.
pub(super) fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Args> {
    let mut parsed = Args::default();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--dir" => parsed.dir = Some(PathBuf::from(it.next().context("--dir needs a value")?)),
            "--planner" => parsed.planner = it.next().context("--planner needs a value")?,
            "--conversation" => parsed.conversation = Some(it.next().context("--conversation needs a value")?).filter(|s| !s.is_empty()),
            "--avoid" => {
                for pair in it.next().context("--avoid needs a value")?.split(',').filter(|p| !p.is_empty()) {
                    let (provider, model) = pair.split_once(':').with_context(|| format!("--avoid takes provider:model, not {pair}"))?;
                    parsed.avoid.insert((provider.parse().map_err(anyhow::Error::msg)?, model.to_string()));
                }
            }
            other => anyhow::bail!("unknown option {other} ({USAGE})"),
        }
    }
    Ok(parsed)
}

/// `policy_for` builds what workers answer to (privacy policy, permission mode) from the
/// state directory and the project.
pub async fn run(policy_for: PolicyFor) -> Result<()> {
    let Args { dir, planner, avoid, conversation } = parse_args(std::env::args().skip(1))?;
    let dir = match dir {
        Some(d) => d,
        None => std::env::current_dir()?,
    };
    let lazy = Arc::new(Lazy { dir, planner, avoid, conversation, cell: OnceCell::new(), policy_for });
    let state = log::state_dir();
    if let Some(state) = &state {
        remove_stale_delegate_configs(state, &config_owner_alive, std::time::SystemTime::now());
    }
    if state.is_some_and(|s| has_leftovers(&s)) {
        let warm = lazy.clone();
        tokio::spawn(async move {
            let _ = warm.delegator().await;
        });
    }
    let server = Server { api: lazy };

    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    let writer = tokio::spawn(async move {
        let mut out = tokio::io::stdout();
        while let Some(line) = rx.recv().await {
            if out.write_all(line.as_bytes()).await.is_err() || out.write_all(b"\n").await.is_err() || out.flush().await.is_err() {
                break;
            }
        }
    });

    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    let mut in_flight = JoinSet::new();
    while let Some(line) = lines.next_line().await? {
        if line.trim().is_empty() {
            continue;
        }
        let (server, tx) = (server.clone(), tx.clone());
        in_flight.spawn(async move {
            if let Some(reply) = handle(&line, &server).await {
                let _ = tx.send(reply);
            }
        });
    }
    while in_flight.join_next().await.is_some() {}
    drop(tx);
    let _ = writer.await;
    Ok(())
}
