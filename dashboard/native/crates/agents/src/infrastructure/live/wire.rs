//! The files jev-code leaves in its state folder, read as they are written there, and turned
//! into plain facts at once: nothing outside this module sees a wire type.
//!
//! - `inflight-<pid>.json`: a turn running in a terminal (`jev-turn`'s crash marker).
//! - `workers/<id>.json`: a worker on record (`jev-orchestration`'s registry).
//! - `workers/<id>.activity`: its tool count and latest tool call, two lines.
//! - `workers/logs/<id>.jsonl`: its steps, one JSON object per line.

use serde::Deserialize;

/// A turn running in a terminal.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TurnFact {
    /// The `jev-code` process running it.
    pub pid: u32,
    /// When it started (ms since the epoch).
    pub started_ms: u64,
    /// The folder it runs in.
    pub project: String,
    /// The first line of the prompt, redacted.
    pub prompt: String,
}

/// The process that owns a worker.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OwnerFact {
    /// Its process id.
    pub pid: u32,
    /// Its start time in clock ticks since boot, when saved (tells a reused pid apart).
    pub start: Option<u64>,
}

/// A worker on record.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkerFact {
    /// Its id (the file's name).
    pub id: String,
    /// The repository it works on.
    pub repo: String,
    /// The provider's id (`claude`, `codex`, …).
    pub provider: String,
    /// The model id.
    pub model: String,
    /// When it was created (ms since the epoch).
    pub created_ms: u64,
    /// Still working, as its server last saved.
    pub running: bool,
    /// The server that runs it.
    pub owner: Option<OwnerFact>,
    /// The part of the plan it carries (may be empty).
    pub title: String,
    /// 1 for the first worker on the part, 2 for one that took over, …
    pub attempt: u32,
}

/// One step of a worker's log.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StepFact {
    /// A tool call, as a one-line summary (`Bash cargo test`).
    Tool(String),
    /// The result of the tool call before it.
    Result {
        /// It succeeded.
        ok: bool,
    },
    /// Something it said.
    Said(String),
    /// Something it thought.
    Thought,
}

#[derive(Deserialize)]
struct MarkerWire {
    pid: u32,
    started_ms: u64,
    #[serde(default)]
    project: String,
    #[serde(default)]
    prompt: String,
}

#[derive(Deserialize)]
struct OwnerWire {
    pid: u32,
    #[serde(default)]
    start: Option<u64>,
}

#[derive(Deserialize, Default)]
struct PartWire {
    #[serde(default)]
    title: String,
    #[serde(default)]
    attempt: u32,
}

#[derive(Deserialize)]
struct WorkerWire {
    worker_id: String,
    #[serde(default)]
    repo: String,
    #[serde(default)]
    provider: String,
    #[serde(default)]
    model: String,
    #[serde(default)]
    created_ms: u64,
    #[serde(default)]
    running: bool,
    #[serde(default)]
    owner: Option<OwnerWire>,
    #[serde(default)]
    part: PartWire,
}

#[derive(Deserialize)]
struct StepWire<'a> {
    k: &'a str,
    #[serde(default)]
    ok: Option<bool>,
    #[serde(default, borrow)]
    t: std::borrow::Cow<'a, str>,
}

/// The marker `bytes` hold; `None` for anything else.
pub fn parse_marker(bytes: &[u8]) -> Option<TurnFact> {
    let wire: MarkerWire = serde_json::from_slice(bytes).ok()?;
    Some(TurnFact {
        pid: wire.pid,
        started_ms: wire.started_ms,
        project: wire.project,
        prompt: wire.prompt,
    })
}

/// Whether a worker id is safe as a file name (the registry's own rule).
pub fn plain_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The worker record `bytes` hold; `None` for a corrupt one or an id that is not plain.
pub fn parse_worker(bytes: &[u8]) -> Option<WorkerFact> {
    let wire: WorkerWire = serde_json::from_slice(bytes).ok()?;
    if !plain_id(&wire.worker_id) {
        return None;
    }
    Some(WorkerFact {
        id: wire.worker_id,
        repo: wire.repo,
        provider: wire.provider,
        model: wire.model,
        created_ms: wire.created_ms,
        running: wire.running,
        owner: wire.owner.map(|o| OwnerFact { pid: o.pid, start: o.start }),
        title: wire.part.title,
        attempt: wire.part.attempt.max(1),
    })
}

/// One line of a worker's log; `None` for a line it can't read.
pub fn parse_step(line: &[u8]) -> Option<StepFact> {
    let wire: StepWire<'_> = serde_json::from_slice(line).ok()?;
    Some(match wire.k {
        "tool" => StepFact::Tool(wire.t.into_owned()),
        "result" => StepFact::Result { ok: wire.ok.unwrap_or(true) },
        "said" => StepFact::Said(wire.t.into_owned()),
        "thought" => StepFact::Thought,
        _ => return None,
    })
}

/// A worker's activity file: how many tool calls, and the latest.
pub fn parse_activity(text: &str) -> Option<(u32, String)> {
    let (count, latest) = text.split_once('\n')?;
    Some((count.trim().parse().ok()?, latest.trim().to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_marker_reads_and_garbage_does_not() {
        let fact = parse_marker(br#"{"pid":42,"started_ms":7,"project":"/p","prompt":"fix it"}"#);
        assert_eq!(
            fact,
            Some(TurnFact { pid: 42, started_ms: 7, project: "/p".into(), prompt: "fix it".into() })
        );
        assert_eq!(parse_marker(b"garbage"), None);
    }

    #[test]
    fn an_old_worker_record_reads_with_defaults_and_a_bad_id_is_refused() {
        let old = parse_worker(br#"{"worker_id":"w1","path":"/x","repo":"/r","provider":"codex","model":"gpt-5.5","created_ms":3}"#);
        let old = old.expect("an old record reads");
        assert!(!old.running && old.owner.is_none() && old.title.is_empty() && old.attempt == 1);
        assert_eq!(parse_worker(br#"{"worker_id":"../evil"}"#), None);
    }

    #[test]
    fn steps_and_activity_read() {
        assert_eq!(parse_step(br#"{"k":"tool","ok":null,"t":"Bash cargo test"}"#), Some(StepFact::Tool("Bash cargo test".into())));
        assert_eq!(parse_step(br#"{"k":"result","ok":false,"t":"exit 1"}"#), Some(StepFact::Result { ok: false }));
        assert_eq!(parse_step(br#"{"k":"said","t":"Done \"quoted\""}"#), Some(StepFact::Said("Done \"quoted\"".into())));
        assert_eq!(parse_step(br#"{"k":"other","t":""}"#), None);
        assert_eq!(parse_activity("12\nBash cargo test"), Some((12, "Bash cargo test".into())));
        assert_eq!(parse_activity("x\ny"), None);
    }
}
