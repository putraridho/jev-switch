//! Codex's app-server protocol (`codex app-server`): JSON-RPC over stdio, one message a line,
//! without the `jsonrpc` field. `codex exec` rejects every approval it receives and cancels an
//! MCP tool approval; the app server instead asks its client and waits, so jev passes each
//! question to its approver and writes the answer back (see `approvals`).
//!
//! One turn: `initialize`, the `initialized` notification, `thread/start` (or `thread/resume`
//! with the saved thread id), then `turn/start`. The server streams `item/*` notifications and
//! sends its questions as requests until `turn/completed`; stdin then closes and it exits.
//! Protocol: `codex app-server generate-json-schema` (checked against codex 0.177.1: its
//! changes since 0.175.0 only add optional fields, so every message jev reads or sends is the same).

use serde_json::{json, Value};

use super::command::approval_policy;
use super::stream_events::{started_events, usage_of};
use super::CodexBackend;
use crate::{Event, Finish, TurnRequest, Usage};

pub(super) mod approvals;
mod items;
mod user_input;

/// The ids of jev's own requests, one of each per turn.
const INITIALIZE: u64 = 1;
const THREAD: u64 = 2;
const TURN: u64 = 3;

/// One framed message for the server's stdin.
fn line(message: Value) -> String {
    format!("{message}\n")
}

fn request(id: u64, method: &str, params: Value) -> String {
    line(json!({"id": id, "method": method, "params": params}))
}

/// The `initialize` request that opens the conversation; also what a handshake can send to
/// learn that the CLI still speaks the protocol, without starting a thread.
pub fn initialize_request() -> String {
    let version = env!("CARGO_PKG_VERSION");
    request(INITIALIZE, "initialize", json!({"clientInfo": {"name": "jev-code", "title": "jev-code", "version": version}}))
}

impl CodexBackend {
    /// Forget the previous turn and open this one.
    pub(super) fn start(&self, req: &TurnRequest) -> String {
        *self.state() = super::TurnState { request: Some(req.clone()), ..super::TurnState::default() };
        initialize_request()
    }

    /// What one message from the server means: a question for the person, news of the turn,
    /// or the answer to one of jev's requests.
    pub(super) fn on_message(&self, message: &Value) -> Vec<Event> {
        let params = &message["params"];
        match (message["method"].as_str(), message.get("id")) {
            (Some(method), Some(id)) => self.server_request(method, id, params),
            (Some(method), None) => self.notification(method, params),
            (None, Some(id)) => self.response(id, message),
            (None, None) => vec![],
        }
    }

    fn response(&self, id: &Value, message: &Value) -> Vec<Event> {
        let Some(id) = id.as_u64().filter(|id| (INITIALIZE..=TURN).contains(id)) else { return vec![] };
        if let Some(error) = message.get("error") {
            let text = error["message"].as_str().filter(|m| !m.trim().is_empty()).unwrap_or("request failed");
            return vec![Event::Failed { message: format!("codex app-server: {text}") }];
        }
        let result = &message["result"];
        let mut state = self.state();
        let Some(req) = state.request.clone() else { return vec![] };
        match id {
            INITIALIZE => {
                let (method, params) = self.thread_request(&req);
                state.outbound.push(line(json!({"method": "initialized"})));
                state.outbound.push(request(THREAD, method, params));
            }
            THREAD => {
                let Some(thread) = result["thread"]["id"].as_str() else {
                    return vec![Event::Failed { message: "codex app-server returned no thread id".into() }];
                };
                state.thread_id = Some(thread.to_string());
                state.outbound.push(request(TURN, "turn/start", json!({"threadId": thread, "input": turn_input(&req)})));
            }
            _ => state.turn_id = result["turn"]["id"].as_str().map(String::from),
        }
        vec![]
    }

    /// `thread/start` for a new conversation, `thread/resume` for a saved one. The approval
    /// policy and the turn's settings ([`CodexBackend::thread_config`]) go with both, and
    /// approvals go to the person (`user`), never to a reviewer model the person's own config
    /// may name.
    fn thread_request(&self, req: &TurnRequest) -> (&'static str, Value) {
        let mut params = json!({
            "cwd": req.dir,
            "model": req.model,
            "sandbox": self.sandbox_for(req),
            "approvalPolicy": approval_policy(req.mode),
            "approvalsReviewer": "user",
        });
        if let Some(config) = self.thread_config(req) {
            params["config"] = config;
        }
        match &req.session_id {
            Some(thread) => {
                params["threadId"] = json!(thread);
                ("thread/resume", params)
            }
            None => ("thread/start", params),
        }
    }

    fn notification(&self, method: &str, params: &Value) -> Vec<Event> {
        let ours = params["threadId"].as_str().is_none_or(|t| self.state().thread_id.as_deref() == Some(t));
        if !ours {
            return vec![];
        }
        match method {
            "item/started" => {
                self.remember_item(&params["item"]);
                started_events(&items::exec_item(&params["item"]))
            }
            "item/completed" => self.completed_events(&items::exec_item(&params["item"])),
            "thread/tokenUsage/updated" => {
                self.state().token_usage = params["tokenUsage"].clone();
                vec![]
            }
            "error" if params["willRetry"] != true => {
                self.state().last_error = params["error"]["message"].as_str().map(String::from);
                vec![]
            }
            "turn/completed" => self.turn_completed(&params["turn"]),
            "serverRequest/resolved" => self.resolved(&params["requestId"]),
            _ => vec![],
        }
    }

    fn turn_completed(&self, turn: &Value) -> Vec<Event> {
        let (text, thread, usage, failure) = {
            let state = self.state();
            let failure = turn["error"]["message"].as_str().map(String::from).or_else(|| state.last_error.clone());
            (state.answer.clone(), state.thread_id.clone(), state.token_usage.clone(), failure)
        };
        match turn["status"].as_str() {
            Some("completed") => {
                let usage = self.turn_usage(&usage, thread.as_deref());
                vec![Event::Finished(Finish { text, session_id: thread, usage })]
            }
            status => {
                let message = failure.unwrap_or_else(|| format!("codex turn {}", status.unwrap_or("ended")));
                vec![Event::Failed { message }]
            }
        }
    }

    /// The turn's consumption from the last `thread/tokenUsage/updated`, as `codex exec`
    /// reported it: the `total`. The context size is the last request alone (`last`), and the
    /// window the one the server names; the thread's rollout stands in for either when missing.
    fn turn_usage(&self, token_usage: &Value, thread: Option<&str>) -> Usage {
        let total = &token_usage["total"];
        let usage = json!({
            "input_tokens": total["inputTokens"],
            "cached_input_tokens": total["cachedInputTokens"],
            "output_tokens": total["outputTokens"],
        });
        let (reported, reported_window) = (token_usage["last"]["inputTokens"].as_u64(), Usage::narrow(token_usage["modelContextWindow"].as_u64()));
        let facts = if reported.is_none() || reported_window.is_none() { self.last_request(thread) } else { None };
        let last_request = reported.or_else(|| facts.map(|f| f.input_tokens));
        let window = reported_window.or_else(|| Usage::narrow(facts.and_then(|f| f.window_tokens)));
        usage_of(&usage, last_request, window)
    }

    /// Keep what a later approval question needs to say what it is about: the files a patch
    /// changes.
    fn remember_item(&self, item: &Value) {
        if item["type"] != "fileChange" {
            return;
        }
        let Some(id) = item["id"].as_str() else { return };
        let paths = item["changes"].as_array().into_iter().flatten().filter_map(|c| c["path"].as_str()).map(String::from).collect();
        self.state().file_changes.insert(id.to_string(), paths);
    }
}

/// The prompt, with every image attached by path: the protocol takes a path as JSON, so even
/// one with a comma (which `exec --image` split) goes as an image.
fn turn_input(req: &TurnRequest) -> Value {
    let text = std::iter::once(json!({"type": "text", "text": req.prompt, "text_elements": []}));
    let images = req.images.iter().map(|path| json!({"type": "localImage", "path": path}));
    Value::Array(text.chain(images).collect())
}
