//! Answering a terminal turn's posted question: Flashboard leaves `asks/<stem>.answer.json`
//! beside it (jev-turn's ask board, v1). The file is written whole to a private temporary
//! file and then linked into place, which fails when an answer is already there, so the first
//! answer is the only one and jev-code never reads half a file. jev-code decides which answer
//! wins (this one or a key in its terminal) and leaves `<stem>.settled.json`.

use std::io::Write as _;
use std::path::Path;

use serde::Serialize;

use super::wire::{self, SettledBy};
use crate::application::ports::{Decision, Delivered};

/// One question's answer on the wire.
#[derive(Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum QuestionAnswer {
    Picked {
        labels: Vec<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        other: Option<String>,
    },
    Skipped(&'static str),
}

/// An answer on the wire (v1).
#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub enum Answer {
    AllowOnce { v: u32 },
    AllowAlways { v: u32 },
    Deny { v: u32, note: String },
    Questions { v: u32, answers: Vec<QuestionAnswer> },
}

const V: u32 = 1;

/// The answer to an approval.
pub fn decision_answer(decision: Decision, note: &str) -> Answer {
    match decision {
        Decision::AllowOnce => Answer::AllowOnce { v: V },
        Decision::AllowAlways => Answer::AllowAlways { v: V },
        Decision::Deny => Answer::Deny { v: V, note: note.trim().to_owned() },
    }
}

/// The answer to the model's questions: `text` answers the first (a choice when it is one,
/// else in the person's words); the rest are skipped.
pub fn question_answer(text: &str, choices: &[String], asked: usize) -> Answer {
    let text = text.trim();
    let first = if choices.iter().any(|c| c == text) {
        QuestionAnswer::Picked { labels: vec![text.to_owned()], other: None }
    } else {
        QuestionAnswer::Picked { labels: Vec::new(), other: Some(text.to_owned()) }
    };
    let answers = std::iter::once(first).chain(std::iter::repeat_with(|| QuestionAnswer::Skipped("declined")).take(asked.saturating_sub(1))).collect();
    Answer::Questions { v: V, answers }
}

/// Why the question `stem` is gone: jev-code's settled note says who answered it; with none,
/// the turn ended first.
fn gone(dir: &Path, stem: &str) -> Delivered {
    match std::fs::read(dir.join(format!("{stem}.settled.json"))).ok().and_then(|b| wire::parse_settled(&b)) {
        Some(by) => Delivered::AlreadyAnswered { in_terminal: by == SettledBy::Terminal },
        None => Delivered::TurnEnded,
    }
}

/// Leaves `answer` for the question `stem` in `dir` (the `asks` folder).
pub fn send(dir: &Path, stem: &str, answer: &Answer) -> Delivered {
    if !dir.join(format!("{stem}.json")).exists() {
        return gone(dir, stem);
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
    let Ok(text) = serde_json::to_string(answer) else { return Delivered::TurnEnded };
    let written = options.open(&tmp).and_then(|mut f| f.write_all(text.as_bytes()).and_then(|()| f.sync_all()));
    let linked = written.and_then(|()| std::fs::hard_link(&tmp, &target));
    let _ = std::fs::remove_file(&tmp);
    match linked {
        Ok(()) => Delivered::Sent,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Delivered::AlreadyAnswered { in_terminal: false },
        Err(_) => gone(dir, stem),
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

    fn wire(answer: &Answer) -> String {
        serde_json::to_string(answer).unwrap()
    }

    #[test]
    fn the_first_answer_is_the_only_one() {
        let dir = scratch("first");
        assert_eq!(send(&dir, "7-1", &decision_answer(Decision::AllowOnce, "")), Delivered::TurnEnded, "nothing asked");
        std::fs::write(dir.join("7-1.json"), "{}").unwrap();
        assert_eq!(send(&dir, "7-1", &decision_answer(Decision::Deny, " use /tmp ")), Delivered::Sent);
        assert_eq!(send(&dir, "7-1", &decision_answer(Decision::AllowOnce, "")), Delivered::AlreadyAnswered { in_terminal: false });
        assert_eq!(std::fs::read_to_string(dir.join("7-1.answer.json")).unwrap(), r#"{"answer":"deny","v":1,"note":"use /tmp"}"#);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "no temporary file is left");
    }

    #[test]
    fn a_question_settled_in_the_terminal_says_so() {
        let dir = scratch("settled");
        std::fs::write(dir.join("7-2.settled.json"), r#"{"v":1,"by":"terminal"}"#).unwrap();
        assert_eq!(send(&dir, "7-2", &decision_answer(Decision::AllowOnce, "")), Delivered::AlreadyAnswered { in_terminal: true });
        std::fs::write(dir.join("7-3.settled.json"), r#"{"v":1,"by":"flashboard"}"#).unwrap();
        assert_eq!(send(&dir, "7-3", &decision_answer(Decision::AllowOnce, "")), Delivered::AlreadyAnswered { in_terminal: false });
    }

    #[test]
    fn a_question_is_answered_with_a_choice_or_in_words() {
        let choices = vec!["Yes".to_owned(), "No".to_owned()];
        assert_eq!(wire(&question_answer("Yes", &choices, 2)), r#"{"answer":"questions","v":1,"answers":[{"labels":["Yes"]},"declined"]}"#);
        assert_eq!(wire(&question_answer(" Only commit ", &choices, 1)), r#"{"answer":"questions","v":1,"answers":[{"labels":[],"other":"Only commit"}]}"#);
        assert_eq!(wire(&decision_answer(Decision::AllowAlways, "x")), r#"{"answer":"allow_always","v":1}"#);
    }
}
