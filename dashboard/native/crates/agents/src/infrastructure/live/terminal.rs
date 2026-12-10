//! The terminal side: turns running in `jev-code` and the workers on record, followed in
//! jev-code's state folder. One poll costs a few `stat`s when nothing changed: a folder is
//! listed again only when its modification time moves, a record is parsed again only when
//! its own does, and a worker's log is read from where the last poll stopped.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::tail::LineTail;
use super::wire::{self, AskFact, OwnerFact, SettledBy, StepFact, TurnFact, WorkerFact};

/// The most log steps kept per worker (the turn view shows the latest); the list is cut
/// back to this once it holds twice as many.
const KEEP_STEPS: usize = 200;

/// Whether a process still runs. Injected, so tests need no real processes.
pub trait Liveness: Send {
    /// True while the process with `pid` (and, when given, that start time) runs.
    fn alive(&self, pid: u32, start: Option<u64>) -> bool;

    /// True while the process with `pid` runs and started no later than `since_ms` (ms since
    /// the epoch): a newer process given the same number is not the one that wrote a marker.
    fn runs_since(&self, pid: u32, since_ms: u64) -> bool {
        let _ = since_ms;
        self.alive(pid, None)
    }
}

/// Real liveness from `/proc`; where there is none, every process counts as alive.
#[derive(Clone, Copy, Debug, Default)]
pub struct ProcLiveness;

/// The start time of `pid` in clock ticks since boot (field 22 of `/proc/<pid>/stat`).
fn proc_start(pid: u32) -> Option<u64> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    stat.rsplit_once(')')?.1.split_whitespace().nth(19)?.parse().ok()
}

/// When the machine booted (ms since the epoch), from `/proc/stat`.
fn boot_ms() -> Option<u64> {
    let stat = std::fs::read_to_string("/proc/stat").ok()?;
    let secs: u64 = stat.lines().find_map(|line| line.strip_prefix("btime "))?.trim().parse().ok()?;
    secs.checked_mul(1000)
}

/// `/proc` counts process start times in USER_HZ, which Linux fixes at 100 per second.
const MS_PER_TICK: u64 = 10;
/// The slack between a turn's process starting and its marker being written.
const MARKER_SLACK_MS: u64 = 2000;

impl Liveness for ProcLiveness {
    fn alive(&self, pid: u32, start: Option<u64>) -> bool {
        if !Path::new("/proc/self").exists() {
            return true;
        }
        Path::new(&format!("/proc/{pid}")).exists() && start.zip(proc_start(pid)).is_none_or(|(then, now)| then == now)
    }

    fn runs_since(&self, pid: u32, since_ms: u64) -> bool {
        if !self.alive(pid, None) {
            return false;
        }
        let started = proc_start(pid).and_then(|ticks| boot_ms()?.checked_add(ticks.checked_mul(MS_PER_TICK)?));
        started.is_none_or(|started| started <= since_ms.saturating_add(MARKER_SLACK_MS))
    }
}

/// A file's modification time and size: when either moves, it is read again.
type Stamp = Option<(SystemTime, u64)>;

fn stamp(path: &Path) -> Stamp {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// One followed worker.
#[derive(Debug)]
pub struct Followed {
    /// Its record.
    pub fact: WorkerFact,
    record: Stamp,
    /// Its tool count and latest call.
    pub activity: Option<(u32, String)>,
    activity_stamp: Stamp,
    log: LineTail,
    /// Its latest steps, oldest first.
    pub steps: Vec<StepFact>,
    /// Whether its server runs.
    pub alive: bool,
}

/// What the terminal side shows now.
#[derive(Debug, Default)]
pub struct TerminalScan {
    state: PathBuf,
    state_stamp: Stamp,
    workers_stamp: Stamp,
    turns: Vec<(TurnFact, bool)>,
    workers: BTreeMap<String, Followed>,
    asks_stamp: Stamp,
    /// The questions terminal turns wait on, by process then number.
    asks: Vec<AskFact>,
    /// Who settled the questions answered lately, by stem.
    settled: BTreeMap<String, SettledBy>,
}

impl TerminalScan {
    /// A scan of the state folder `state`; nothing is read yet.
    pub fn new(state: PathBuf) -> Self {
        Self { state, ..Self::default() }
    }

    /// The turns running in a terminal now.
    pub fn turns(&self) -> impl Iterator<Item = &TurnFact> {
        self.turns.iter().filter(|(_, alive)| *alive).map(|(turn, _)| turn)
    }

    /// The question the turn of process `pid` waits on now (its oldest open one).
    pub fn ask_of(&self, pid: u32) -> Option<&AskFact> {
        self.asks.iter().find(|ask| ask.pid == pid)
    }

    /// Who settled the question with this stem, when it was settled lately.
    pub fn settled_by(&self, stem: &str) -> Option<SettledBy> {
        self.settled.get(stem).copied()
    }

    /// The workers on record.
    pub fn workers(&self) -> impl Iterator<Item = &Followed> {
        self.workers.values()
    }

    /// Reads what changed since the last poll; true when anything did.
    pub fn poll(&mut self, liveness: &dyn Liveness) -> bool {
        let mut changed = self.poll_turns(liveness);
        changed |= self.poll_workers(liveness);
        changed |= self.poll_asks();
        changed
    }

    fn poll_turns(&mut self, liveness: &dyn Liveness) -> bool {
        let mut changed = false;
        let now = stamp_dir(&self.state);
        if now != self.state_stamp {
            self.state_stamp = now;
            let mut turns: Vec<TurnFact> = list(&self.state, |name| name.starts_with("inflight-") && name.ends_with(".json"))
                .filter_map(|path| wire::parse_marker(&std::fs::read(path).ok()?))
                .collect();
            turns.sort_by_key(|turn| turn.started_ms);
            let fresh: Vec<(TurnFact, bool)> = turns.into_iter().map(|turn| (turn, true)).collect();
            if fresh.iter().map(|(t, _)| t).ne(self.turns.iter().map(|(t, _)| t)) {
                self.turns = fresh;
                changed = true;
            }
        }
        for (turn, alive) in &mut self.turns {
            let now = liveness.runs_since(turn.pid, turn.started_ms);
            changed |= now != *alive;
            *alive = now;
        }
        changed
    }

    /// Lists `asks/` again when it changed: the open questions and the settled notes.
    fn poll_asks(&mut self) -> bool {
        let dir = self.state.join("asks");
        let now = stamp_dir(&dir);
        if now == self.asks_stamp {
            return false;
        }
        self.asks_stamp = now;
        let mut asks: Vec<AskFact> = Vec::new();
        let mut settled = BTreeMap::new();
        for path in list(&dir, |name| name.ends_with(".json")) {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_owned();
            if let Some(stem) = name.strip_suffix(".settled.json") {
                if let Some(by) = std::fs::read(&path).ok().and_then(|b| wire::parse_settled(&b)) {
                    settled.insert(stem.to_owned(), by);
                }
            } else if !name.ends_with(".answer.json") {
                // The file's name must be the question's own: a stray copy is not trusted.
                if let Some(ask) = std::fs::read(&path).ok().and_then(|b| wire::parse_ask(&b)).filter(|a| name == format!("{}.json", a.stem())) {
                    asks.push(ask);
                }
            }
        }
        asks.sort_by_key(|a| (a.pid, a.n));
        let changed = asks != self.asks || settled != self.settled;
        self.asks = asks;
        self.settled = settled;
        changed
    }

    fn poll_workers(&mut self, liveness: &dyn Liveness) -> bool {
        let dir = self.state.join("workers");
        let mut changed = false;
        let now = stamp_dir(&dir);
        if now != self.workers_stamp {
            self.workers_stamp = now;
            changed |= self.relist(&dir);
        }
        for followed in self.workers.values_mut() {
            changed |= followed.poll(&dir, liveness);
        }
        changed
    }

    /// Lists the records again: new ones are followed, gone ones dropped, changed ones read.
    fn relist(&mut self, dir: &Path) -> bool {
        let mut changed = false;
        let mut seen: Vec<String> = Vec::new();
        for path in list(dir, |name| name.ends_with(".json")) {
            let Some(id) = path.file_stem().and_then(|s| s.to_str()).filter(|id| wire::plain_id(id)).map(str::to_owned) else {
                continue;
            };
            let now = stamp(&path);
            seen.push(id.clone());
            if self.workers.get(&id).is_some_and(|w| w.record == now) {
                continue;
            }
            let Some(fact) = std::fs::read(&path).ok().and_then(|bytes| wire::parse_worker(&bytes)) else {
                continue;
            };
            changed = true;
            match self.workers.get_mut(&id) {
                Some(followed) => {
                    followed.fact = fact;
                    followed.record = now;
                }
                None => {
                    let log = LineTail::new(dir.join("logs").join(format!("{id}.jsonl")));
                    let followed = Followed { fact, record: now, activity: None, activity_stamp: None, log, steps: Vec::new(), alive: true };
                    self.workers.insert(id, followed);
                }
            }
        }
        let before = self.workers.len();
        self.workers.retain(|id, _| seen.contains(id));
        changed || before != self.workers.len()
    }
}

impl Followed {
    /// Reads its activity, its new log lines and its server's liveness; true when any moved.
    fn poll(&mut self, dir: &Path, liveness: &dyn Liveness) -> bool {
        if !self.fact.running {
            return false;
        }
        let mut changed = false;
        let activity = dir.join(format!("{}.activity", self.fact.id));
        let now = stamp(&activity);
        if now != self.activity_stamp {
            self.activity_stamp = now;
            self.activity = std::fs::read_to_string(&activity).ok().and_then(|t| wire::parse_activity(&t));
            changed = true;
        }
        let steps = &mut self.steps;
        let read = self.log.poll(&mut |line| {
            if let Some(step) = wire::parse_step(line) {
                steps.push(step);
            }
        });
        if steps.len() > KEEP_STEPS.saturating_mul(2) {
            steps.drain(..steps.len().saturating_sub(KEEP_STEPS));
        }
        changed |= read > 0;
        let alive = self.fact.owner.is_some_and(|OwnerFact { pid, start }| liveness.alive(pid, start));
        changed |= alive != self.alive;
        self.alive = alive;
        changed
    }
}

/// A folder's stamp (its modification time moves when an entry is added, removed or renamed).
fn stamp_dir(dir: &Path) -> Stamp {
    stamp(dir)
}

/// The files in `dir` whose names pass `keep`.
fn list(dir: &Path, keep: impl Fn(&str) -> bool) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(move |entry| entry.file_name().to_str().is_some_and(&keep))
        .map(|entry| entry.path())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    struct Fake(Vec<u32>);

    impl Liveness for Fake {
        fn alive(&self, pid: u32, _: Option<u64>) -> bool {
            self.0.contains(&pid)
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("flashboard-agents-scan-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("workers/logs")).unwrap();
        dir
    }

    #[test]
    fn turns_come_and_go_with_their_markers_and_processes() {
        let state = scratch("turns");
        let mut scan = TerminalScan::new(state.clone());
        let live = Fake(vec![10]);
        assert!(!scan.poll(&live) || scan.turns().count() == 0);
        std::fs::write(state.join("inflight-10.json"), r#"{"pid":10,"started_ms":5,"project":"/p/jev","prompt":"fix"}"#).unwrap();
        std::fs::write(state.join("inflight-11.json"), r#"{"pid":11,"started_ms":6,"project":"/p/jev","prompt":"crashed"}"#).unwrap();
        // A folder's time can stay put within its clock's step: force a fresh listing.
        scan.state_stamp = None;
        assert!(scan.poll(&live));
        assert_eq!(scan.turns().map(|t| t.prompt.as_str()).collect::<Vec<_>>(), ["fix"], "a dead process's marker is a crash, not a turn");
        assert!(!scan.poll(&live), "nothing changed");
        assert!(scan.poll(&Fake(vec![])), "its process ended");
        assert_eq!(scan.turns().count(), 0);
    }

    #[test]
    fn a_turns_open_question_and_who_settled_the_last_one_are_read() {
        let state = scratch("asks");
        std::fs::create_dir_all(state.join("asks")).unwrap();
        let mut scan = TerminalScan::new(state.clone());
        scan.poll(&Fake(vec![]));
        assert!(scan.ask_of(10).is_none());
        std::fs::write(state.join("asks/10-2.json"), r#"{"v":1,"pid":10,"n":2,"asked_ms":5,"kind":"approval","tool":"Bash","summary":"rm x","mode":"ask"}"#).unwrap();
        std::fs::write(state.join("asks/10-1.settled.json"), r#"{"v":1,"by":"terminal"}"#).unwrap();
        std::fs::write(state.join("asks/10-9.json"), r#"{"v":1,"pid":10,"n":2,"asked_ms":5,"kind":"approval","tool":"Bash","summary":"stray","mode":"ask"}"#).unwrap();
        scan.asks_stamp = None;
        assert!(scan.poll(&Fake(vec![])));
        assert_eq!(scan.ask_of(10).map(AskFact::stem).as_deref(), Some("10-2"));
        assert_eq!(scan.asks.len(), 1, "a file named for another question is not read");
        assert_eq!(scan.settled_by("10-1"), Some(SettledBy::Terminal));
        std::fs::remove_file(state.join("asks/10-2.json")).unwrap();
        scan.asks_stamp = None;
        assert!(scan.poll(&Fake(vec![])));
        assert!(scan.ask_of(10).is_none());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn this_process_runs_since_now_but_not_since_before_it_started() {
        let me = std::process::id();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
        let now = u64::try_from(now.as_millis()).unwrap();
        assert!(ProcLiveness.runs_since(me, now));
        assert!(!ProcLiveness.runs_since(me, 1_000), "a marker from 1970 is not this process's");
        assert!(!ProcLiveness.runs_since(u32::MAX, now));
    }

    #[test]
    fn a_worker_log_is_read_incrementally() {
        let state = scratch("workers");
        let workers = state.join("workers");
        std::fs::write(workers.join("w1.json"), r#"{"worker_id":"w1","path":"/t","repo":"/r/lunagraph","provider":"codex","model":"gpt-5.5","created_ms":1,"running":true,"owner":{"pid":7},"part":{"title":"tests","attempt":1}}"#).unwrap();
        std::fs::write(workers.join("logs/w1.jsonl"), "{\"k\":\"tool\",\"ok\":null,\"t\":\"Bash ls\"}\n").unwrap();
        let mut scan = TerminalScan::new(state.clone());
        let live = Fake(vec![7]);
        assert!(scan.poll(&live));
        let steps = |scan: &TerminalScan| scan.workers().next().map_or(0, |w| w.steps.len());
        assert_eq!(steps(&scan), 1);
        let mut log = std::fs::OpenOptions::new().append(true).open(workers.join("logs/w1.jsonl")).unwrap();
        writeln!(log, "{{\"k\":\"result\",\"ok\":true,\"t\":\"\"}}").unwrap();
        assert!(scan.poll(&live));
        assert_eq!(steps(&scan), 2, "only the new line was added");
        assert!(!scan.poll(&live));
        std::fs::remove_file(workers.join("w1.json")).unwrap();
        scan.workers_stamp = None;
        assert!(scan.poll(&live));
        assert_eq!(scan.workers().count(), 0, "a removed record is no longer followed");
    }
}
