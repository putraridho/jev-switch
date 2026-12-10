//! Answering a terminal turn's posted question: Flashboard leaves `asks/<stem>.answer.json`
//! beside it (jev-turn's ask board, v1). The file is written whole to a private temporary
//! file and then linked into place, which fails when an answer is already there, so the first
//! answer is the only one and jev-code never reads half a file. jev-code decides which answer
//! wins (this one or a key in its terminal) and leaves `<stem>.settled.json`.

use std::io::Write as _;
use std::path::Path;

use serde_json::{json, Value};

use crate::application::ports::Decision;

/// What became of an answer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Sent {
    /// It is there for jev-code to take.
    Sent,
    /// Another answer got there first (another window), or the question was settled.
    AlreadyAnswered,
    /// The question is gone: settled in the terminal or the turn ended.
    Gone,
}

/// The answer to an approval.
pub fn decision_answer(decision: Decision, note: &str) -> Value {
    match decision {
        Decision::AllowOnce => json!({ "v": 1, "answer": "allow_once" }),
        Decision::AllowAlways => json!({ "v": 1, "answer": "allow_always" }),
        Decision::Deny => json!({ "v": 1, "answer": "deny", "note": note.trim() }),
    }
}

/// The answer to the model's questions: `text` answers the first (a choice when it is one,
/// else in the person's words); the rest are skipped.
pub fn question_answer(text: &str, choices: &[String], asked: usize) -> Value {
    let text = text.trim();
    let first = if choices.iter().any(|c| c == text) { json!({ "labels": [text] }) } else { json!({ "labels": [], "other": text }) };
    let answers: Vec<Value> = std::iter::once(first).chain(std::iter::repeat_n(json!("declined"), asked.saturating_sub(1))).collect();
    json!({ "v": 1, "answer": "questions", "answers": answers })
}

/// Leaves `answer` for the question `stem` in `dir` (the `asks` folder).
pub fn send(dir: &Path, stem: &str, answer: &Value) -> Sent {
    if !dir.join(format!("{stem}.json")).exists() {
        return Sent::Gone;
    }
    let target = dir.join(format!("{stem}.answer.json"));
    let tmp = dir.join(format!("{stem}.answer.tmp-{}", std::process::id()));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let written = options.open(&tmp).and_then(|mut f| f.write_all(answer.to_string().as_bytes()).and_then(|()| f.sync_all()));
    let linked = written.and_then(|()| std::fs::hard_link(&tmp, &target));
    let _ = std::fs::remove_file(&tmp);
    match linked {
        Ok(()) => Sent::Sent,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Sent::AlreadyAnswered,
        Err(_) => Sent::Gone,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("flashboard-agents-answer-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_first_answer_is_the_only_one() {
        let dir = scratch("first");
        assert_eq!(send(&dir, "7-1", &decision_answer(Decision::AllowOnce, "")), Sent::Gone, "nothing asked");
        std::fs::write(dir.join("7-1.json"), "{}").unwrap();
        assert_eq!(send(&dir, "7-1", &decision_answer(Decision::Deny, " use /tmp ")), Sent::Sent);
        assert_eq!(send(&dir, "7-1", &decision_answer(Decision::AllowOnce, "")), Sent::AlreadyAnswered);
        let v: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("7-1.answer.json")).unwrap()).unwrap();
        assert_eq!(v, json!({ "v": 1, "answer": "deny", "note": "use /tmp" }));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "no temporary file is left");
    }

    #[test]
    fn a_question_is_answered_with_a_choice_or_in_words() {
        let choices = vec!["Yes".to_owned(), "No".to_owned()];
        assert_eq!(question_answer("Yes", &choices, 2), json!({ "v": 1, "answer": "questions", "answers": [{ "labels": ["Yes"] }, "declined"] }));
        assert_eq!(question_answer(" Only commit ", &choices, 1), json!({ "v": 1, "answer": "questions", "answers": [{ "labels": [], "other": "Only commit" }] }));
    }
}
