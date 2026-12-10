//! Streamed `session/update` messages: answer text, tool rows and usage.

use std::borrow::Cow;

use serde::Deserialize;
use serde_json::{json, Value};

use super::tool_row::{tool_row_diff, tool_row_summary};
use super::Acp;
use crate::infrastructure::json_object::Object;
use crate::Event;

impl Acp {
    /// The streamed answer text, read straight off the line into borrowed fields: it is most of
    /// what an agent sends, and a full [`Value`] tree per delta cost twice as much. `None` when
    /// the line is anything else, for [`Acp::parse`] to read whole.
    pub(super) fn answer_chunk_line(&mut self, line: &str) -> Option<Vec<Event>> {
        let Object(ChunkLine { method, params: Object(params) }) = serde_json::from_str(line).ok()?;
        let Object(ChunkUpdate { kind, content: Object(content) }) = params.update;
        if method != "session/update" || kind != "agent_message_chunk" || content.kind != "text" {
            return None;
        }
        Some(if self.in_session(Some(params.session_id)) { self.answer_chunk(&content.text) } else { vec![] })
    }

    fn in_session(&self, session: Option<&str>) -> bool {
        self.active && session == self.session.as_deref()
    }

    fn answer_chunk(&mut self, text: &str) -> Vec<Event> {
        self.text.push_str(text);
        if text.is_empty() {
            return vec![];
        }
        vec![Event::TextDelta(text.to_string())]
    }

    pub(super) fn update(&mut self, params: &Value) -> Vec<Event> {
        if !self.in_session(params["sessionId"].as_str()) {
            return vec![];
        }
        let update = &params["update"];
        match update["sessionUpdate"].as_str() {
            Some("agent_message_chunk") if update["content"]["type"] == "text" => {
                return self.answer_chunk(update["content"]["text"].as_str().unwrap_or(""));
            }
            Some("tool_call" | "tool_call_update") => {
                let Some(id) = update["toolCallId"].as_str() else { return vec![] };
                let call = self.calls.entry(id.into()).or_insert_with(|| json!({}));
                if let Some(fields) = update.as_object() {
                    for (k, v) in fields {
                        call[k] = v.clone();
                    }
                }
                let status = call["status"].as_str();
                let ended = matches!(status, Some("completed" | "failed"));
                let mut events = Vec::new();
                if !self.announced.contains(id) {
                    let name = call["name"].as_str().or(call["title"].as_str()).unwrap_or("tool").to_string();
                    let Some(summary) = tool_row_summary(call).or_else(|| ended.then_some(name)) else { return vec![] };
                    self.announced.insert(id.into());
                    self.last_announced = Some(id.into());
                    events.push(Event::Tool(summary));
                }
                if ended && self.last_announced.as_deref() == Some(id) && self.reported.insert(id.into()) {
                    if let Some((path, removed, added)) = tool_row_diff(call) {
                        events.push(Event::Edit { path, removed, added });
                    }
                    events.push(Event::ToolResult { ok: status == Some("completed"), text: String::new(), exit: None });
                }
                return events;
            }
            Some("usage_update") => {
                if let Some(used) = update["used"].as_u64() {
                    self.usage.context_tokens = Some(used);
                }
                if let Some(size) = update["size"].as_u64() {
                    self.usage.window_tokens = crate::Usage::narrow(Some(size));
                }
            }
            _ => {}
        }
        vec![]
    }
}

/// A `session/update` line carrying answer text, as far as [`Acp::answer_chunk_line`] reads it.
/// Any other shape (a missing field, another type, a duplicate key, an array) fails to deserialize
/// and the line is read as a [`Value`] instead, so this never decides differently from [`Acp::update`].
#[derive(Deserialize)]
struct ChunkLine<'a> {
    method: &'a str,
    #[serde(borrow)]
    params: Object<ChunkParams<'a>>,
}

#[derive(Deserialize)]
struct ChunkParams<'a> {
    #[serde(rename = "sessionId")]
    session_id: &'a str,
    #[serde(borrow)]
    update: Object<ChunkUpdate<'a>>,
}

#[derive(Deserialize)]
struct ChunkUpdate<'a> {
    #[serde(rename = "sessionUpdate")]
    kind: &'a str,
    #[serde(borrow)]
    content: Object<ChunkContent<'a>>,
}

#[derive(Deserialize)]
struct ChunkContent<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    #[serde(borrow)]
    text: Cow<'a, str>,
}
