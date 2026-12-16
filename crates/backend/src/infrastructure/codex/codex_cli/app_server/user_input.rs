//! Codex agent questions. IDs and answer arrays stay intact on the wire.
//! Reference: openai/codex app-server-protocol/schema/typescript/v2/
//! ToolRequestUserInput{Params,Question,Response,Answer}.ts (2026-12-16).

use serde_json::{json, Value};
use jev_approval::domain::question::{Answer, Question, QuestionOption, QuestionRequest};

pub(super) fn request(id: String, params: &Value) -> Option<QuestionRequest> {
    let list = params["questions"].as_array()?;
    if list.is_empty() { return None; }
    let mut ids = std::collections::HashSet::new();
    let questions = list.iter().map(|q| {
        let id = q["id"].as_str()?;
        if id.is_empty() || !ids.insert(id) || q["isSecret"] == true { return None; }
        let text = q["question"].as_str()?.to_string();
        if text.trim().is_empty() { return None; }
        let options = match &q["options"] {
            Value::Null => Vec::new(),
            Value::Array(options) => options.iter().map(|o| Some(QuestionOption {
                label: o["label"].as_str()?.to_string(),
                description: o["description"].as_str().unwrap_or_default().to_string(),
            })).collect::<Option<Vec<_>>>()?,
            _ => return None,
        };
        Some(Question { header: q["header"].as_str().unwrap_or_default().to_string(), text, options, multi_select: false })
    }).collect::<Option<Vec<_>>>()?;
    Some(QuestionRequest { id, questions, input: Default::default() })
}

/// Empty answers are Codex's skipped/unavailable response. Never turn a cancellation
/// into text that might be mistaken for the person's choice.
pub(super) fn result(params: &Value, answers: &[Answer]) -> Value {
    let Some(questions) = params["questions"].as_array() else { return json!({"answers": {}}) };
    let mut result = serde_json::Map::new();
    if questions.len() != answers.len() { return json!({"answers": result}); }
    for (q, answer) in questions.iter().zip(answers) {
        let Answer::Picked { labels, other } = answer else { return json!({"answers": {}}) };
        if labels.len() > 1 || labels.iter().any(|label| !q["options"].as_array()
            .is_some_and(|options| options.iter().any(|o| o["label"] == *label))) {
            return json!({"answers": {}});
        }
        let mut values = labels.clone();
        if let Some(text) = other.as_ref().filter(|t| !t.trim().is_empty()) {
            if q["isOther"] != true && q["options"].is_array() { return json!({"answers": {}}); }
            values.push(text.clone());
        }
        if values.is_empty() { return json!({"answers": {}}); }
        if let Some(id) = q["id"].as_str() {
            result.insert(id.to_string(), json!({"answers": values}));
        }
    }
    json!({"answers": result})
}
