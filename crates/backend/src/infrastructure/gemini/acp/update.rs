//! Streamed `session/update` messages: answer text, tool rows and usage.

use serde_json::{json, Value};

use super::tool_row::{tool_row_diff, tool_row_summary};
use super::Acp;
use crate::Event;

impl Acp {
    pub(super) fn update(&mut self, params: &Value) -> Vec<Event> {
        if !self.active || params["sessionId"].as_str() != self.session.as_deref() {
            return vec![];
        }
        let update = &params["update"];
        match update["sessionUpdate"].as_str() {
            Some("agent_message_chunk") if update["content"]["type"] == "text" => {
                let text = update["content"]["text"].as_str().unwrap_or("");
                self.text.push_str(text);
                if !text.is_empty() {
                    return vec![Event::TextDelta(text.to_string())];
                }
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
                // The diff and the result go to the newest row only; an earlier call that
                // finishes later keeps its row without them rather than marking the wrong one.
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
