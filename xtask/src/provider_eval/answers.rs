//! Ask every provider every prompt through the `ask` binary, resumably.

use std::collections::HashSet;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::config::STOP_KINDS;
use super::data::Item;
use super::helpers::{parse_spec, provider_of, read_jsonl};
use super::plan::Plan;
use super::prompts::ANSWER_NOTE;
use super::pyjson::{dumps, J};
use super::pynum::{field, head, py_str, truthy};

/// Runs one `ask` call: `(ask_bin, spec, snapshot, prompt)` gives the ask JSON shape.
pub type Runner<'a> = &'a (dyn Fn(&str, &str, &str, &str) -> Value + Sync);
/// Where progress lines go.
pub type Log<'a> = &'a (dyn Fn(&str) + Sync);

/// How long one `ask` call may take.
pub const ASK_TIMEOUT_SECS: u64 = 3600;

/// The prompt a provider receives; same wording the original Sonnet run used.
pub fn answer_prompt(item: &Item) -> String {
    let text = if item.context.is_empty() { item.prompt.clone() } else { format!("(Earlier in this session: {})\n\n{}", item.context, item.prompt) };
    text + ANSWER_NOTE
}

/// Why `path` cannot be used as the eval snapshot, or None. A git repo must be clean.
pub fn snapshot_problem(path: &Path) -> Option<String> {
    if !path.is_dir() {
        return Some(format!("snapshot {} does not exist", path.display()));
    }
    if path.join(".git").exists() {
        let out = Command::new("git").arg("-C").arg(path).args(["status", "--porcelain"]).output();
        if out.is_ok_and(|o| !String::from_utf8_lossy(&o.stdout).trim().is_empty()) {
            return Some(format!("snapshot {} is a git repo with uncommitted changes", path.display()));
        }
    }
    None
}

fn failure(spec: &str, error: String) -> Value {
    let (provider, model) = parse_spec(spec).unwrap_or_default();
    json!({"provider": provider, "model": model, "ok": false, "text": "", "usage": null,
           "error_kind": "other", "error": format!("ask failed: {error}"), "wall_ms": null})
}

fn os_error_repr(e: &std::io::Error) -> String {
    let name = match e.kind() {
        std::io::ErrorKind::NotFound => "FileNotFoundError",
        std::io::ErrorKind::PermissionDenied => "PermissionError",
        _ => "OSError",
    };
    let text = e.to_string();
    let text = text.split(" (os error").next().unwrap_or(&text);
    match e.raw_os_error() {
        Some(code) => format!("{name}({code}, '{text}')"),
        None => format!("{name}('{text}')"),
    }
}

/// Run `ask_bin provider model snapshot` with the prompt on stdin; the whole stdout when it
/// ends in time.
fn run_ask(ask_bin: &str, provider: &str, model: &str, snapshot: &str, prompt: &str, timeout: Duration) -> Result<String, String> {
    let mut child = Command::new(ask_bin)
        .args([provider, model, snapshot])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| os_error_repr(&e))?;
    let mut stdin = child.stdin.take().expect("piped stdin");
    let mut stdout = child.stdout.take().expect("piped stdout");
    let mut stderr = child.stderr.take().expect("piped stderr");
    let input = prompt.to_string();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(input.as_bytes());
    });
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stdout.read_to_end(&mut bytes);
        bytes
    });
    let drain = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stderr.read_to_end(&mut bytes);
    });
    let start = Instant::now();
    let mut timed_out = false;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() >= timeout => {
                timed_out = true;
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => return Err(os_error_repr(&e)),
        }
    }
    let _ = writer.join();
    let bytes = reader.join().unwrap_or_default();
    let _ = drain.join();
    if timed_out {
        return Err(format!("TimeoutExpired(['{ask_bin}', '{provider}', '{model}', '{snapshot}'], {})", timeout.as_secs()));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// One `ask` call; always returns the ask JSON shape, even if the binary misbehaves.
pub fn call_ask_within(ask_bin: &str, spec: &str, snapshot: &str, prompt: &str, timeout: Duration) -> Value {
    let (provider, model) = match parse_spec(spec) {
        Ok(pm) => pm,
        Err(e) => return failure(spec, format!("ValueError({e:?})")),
    };
    let stdout = match run_ask(ask_bin, &provider, &model, snapshot, prompt, timeout) {
        Ok(out) => out,
        Err(e) => return failure(spec, e),
    };
    let Some(last) = stdout.trim().lines().next_back() else {
        return failure(spec, "IndexError('list index out of range')".to_string());
    };
    match serde_json::from_str::<Value>(last) {
        Ok(v @ Value::Object(_)) => v,
        Ok(_) => failure(spec, "AttributeError(\"ask output is not an object\")".to_string()),
        Err(e) => failure(spec, format!("JSONDecodeError('{e}')")),
    }
}

/// `call_ask_within` with the standard timeout.
pub fn call_ask(ask_bin: &str, spec: &str, snapshot: &str, prompt: &str) -> Value {
    call_ask_within(ask_bin, spec, snapshot, prompt, Duration::from_secs(ASK_TIMEOUT_SECS))
}

pub fn is_finished(row: &Value) -> bool {
    row.get("ok").is_some_and(truthy) || !row.get("error_kind").and_then(Value::as_str).is_some_and(|k| STOP_KINDS.contains(&k))
}

/// The last row per key, in the order keys first appeared.
pub fn latest_by_key<K: std::hash::Hash + Eq + Clone>(rows: &[Value], key: impl Fn(&Value) -> K) -> super::helpers::OrdMap<K, &Value> {
    let mut out = super::helpers::OrdMap::new();
    for r in rows {
        out.insert(key(r), r);
    }
    out
}

pub fn answer_key(row: &Value) -> (String, String) {
    (field(row, "prompt_id"), field(row, "candidate"))
}

/// The (item, provider spec) pairs with no finished answer yet.
pub fn pending_answers<'a>(plan: &'a Plan, rows: &[Value]) -> Vec<(&'a Item, &'a str)> {
    let done: HashSet<(String, String)> = latest_by_key(rows, answer_key).iter().filter(|(_, r)| is_finished(r)).map(|(k, _)| k.clone()).collect();
    plan.items
        .iter()
        .flat_map(|it| plan.providers.iter().map(move |spec| (it, spec.as_str())))
        .filter(|(it, spec)| !done.contains(&(it.id.clone(), spec.to_string())))
        .collect()
}

/// Thread-safe JSONL appender.
pub struct Appender {
    path: PathBuf,
    lock: Mutex<()>,
}

impl Appender {
    pub fn new(path: &Path) -> Appender {
        Appender { path: path.to_path_buf(), lock: Mutex::new(()) }
    }

    pub fn add(&self, row: &J) {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&self.path) {
            let _ = writeln!(f, "{}", dumps(row, None));
        }
    }
}

/// Run `job` over every element with `workers` threads, results in input order.
pub fn parallel_map<T: Sync, R: Send>(items: &[T], workers: usize, job: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<(usize, R)>> = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..workers.max(1).min(items.len().max(1)) {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                let Some(item) = items.get(i) else { break };
                let r = job(item);
                results.lock().unwrap_or_else(|e| e.into_inner()).push((i, r));
            });
        }
    });
    let mut all = results.into_inner().unwrap_or_else(|e| e.into_inner());
    all.sort_by_key(|(i, _)| *i);
    all.into_iter().map(|(_, r)| r).collect()
}

/// Ask every pending (prompt, provider); stops a provider at its first quota error.
pub fn run_answers(plan: &Plan, out_dir: &Path, ask_bin: &str, snapshot: &str, workers: usize, runner: Runner, log: Log) -> usize {
    let out = out_dir.join("answers.jsonl");
    let todo = pending_answers(plan, &read_jsonl(&out));
    let sink = Appender::new(&out);
    let stopped: Mutex<HashSet<String>> = Mutex::new(HashSet::new());
    let rows = parallel_map(&todo, workers, |(item, spec)| {
        let provider = provider_of(spec).to_string();
        if stopped.lock().unwrap_or_else(|e| e.into_inner()).contains(&provider) {
            return None;
        }
        let res = runner(ask_bin, spec, snapshot, &answer_prompt(item));
        let mut row = match J::from_value(&res) {
            J::Obj(fields) => fields,
            _ => Vec::new(),
        };
        row.push(("prompt_id".into(), J::str(&item.id)));
        row.push(("task_type".into(), J::str(&item.task_type)));
        row.push(("candidate".into(), J::str(spec)));
        sink.add(&J::Obj(row));
        let kind = res.get("error_kind").and_then(Value::as_str).unwrap_or_default();
        if STOP_KINDS.contains(&kind) {
            let mut stopped = stopped.lock().unwrap_or_else(|e| e.into_inner());
            if !stopped.contains(&provider) {
                let error = head(&py_str(res.get("error").unwrap_or(&Value::Null)), 120);
                log(&format!("STOP {provider}: {kind} on {} ({error}); its remaining calls are skipped, re-run later to resume", item.id));
            }
            stopped.insert(provider);
        }
        Some(res)
    });
    let made = rows.iter().flatten().count();
    log(&format!("run: {made} calls made, {} skipped (provider stopped)", todo.len() - made));
    made
}
