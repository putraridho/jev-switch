//! The app server's thread items in the shape `stream_events` reads (the `codex exec --json`
//! item), so one set of rules shows both: each v2 field is renamed here and nowhere else.

use serde_json::{json, Value};

/// The exec-shaped item for a v2 `ThreadItem`, `Null` for kinds jev does not show (the
/// person's own message, plans, compaction).
pub(super) fn exec_item(item: &Value) -> Value {
    let status = status(item);
    match item["type"].as_str() {
        Some("agentMessage") => json!({"type": "agent_message", "text": item["text"]}),
        Some("reasoning") => json!({"type": "reasoning", "text": reasoning_text(item)}),
        Some("commandExecution") => json!({
            "type": "command_execution",
            "command": item["command"],
            "aggregated_output": item["aggregatedOutput"],
            "exit_code": item["exitCode"],
            "status": status,
        }),
        Some("fileChange") => json!({"type": "file_change", "changes": item["changes"], "status": status}),
        Some("mcpToolCall") => json!({
            "type": "mcp_tool_call",
            "tool": item["tool"],
            "arguments": item["arguments"],
            "status": status,
            "error": item["error"],
            "result": content_text(&item["result"]["content"]),
        }),
        Some("dynamicToolCall") => json!({
            "type": "tool_call",
            "tool": item["tool"],
            "arguments": item["arguments"],
            "status": if item["success"] == false { "failed" } else { status },
            "result": content_text(&item["contentItems"]),
        }),
        Some("webSearch") => json!({"type": "web_search", "query": item["query"], "status": status}),
        Some("collabAgentToolCall") => json!({"type": "spawn_agent", "prompt": item["prompt"], "status": status}),
        _ => Value::Null,
    }
}

/// The exec spelling of an item's status. A declined command or patch did not run, so it is
/// failed.
fn status(item: &Value) -> &'static str {
    match item["status"].as_str() {
        Some("inProgress") => "in_progress",
        Some("failed" | "declined") => "failed",
        _ => "completed",
    }
}

/// The reasoning summary, or the raw reasoning when there is no summary.
fn reasoning_text(item: &Value) -> String {
    let joined = |key: &str| item[key].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join("\n");
    let summary = joined("summary");
    if summary.trim().is_empty() { joined("content") } else { summary }
}

/// The text parts of a tool's result.
fn content_text(content: &Value) -> String {
    content.as_array().into_iter().flatten().filter_map(|c| c["text"].as_str()).collect::<Vec<_>>().join("\n")
}
