//! Questions the model asks the person (Claude's `AskUserQuestion` tool), and how their
//! answers become the reply the CLI is waiting for.
//!
//! Not a tool approval: no permission mode, rule or "always" answers it. The adapter
//! (`jev_backend`'s Claude wire) turns the CLI's JSON into a [`QuestionRequest`] and a
//! [`Reply`] back into JSON; this module only owns what a question is and what the answers
//! mean. No JSON here.

use super::tool_input::ToolInput;

/// What the CLI is told when the person declined to answer.
pub const DECLINED: &str = "the user declined to answer the questions";
/// What the CLI is told when nobody can be asked (`-p`, piped input, a worker).
pub const NOBODY_THERE: &str = "no one to answer: this session has no terminal to ask the user questions";
/// What the CLI is told when the request held no usable question.
pub const MALFORMED: &str = "the questions were missing or malformed";

/// What separates the chosen labels (and an "Other" text) in one answer.
const JOIN: &str = ", ";

/// One choice of a question.
#[derive(Debug, Clone, PartialEq)]
pub struct QuestionOption {
    pub label: String,
    pub description: String,
}

/// One question: a short `header`, the `text` (also the key its answer is sent under), the
/// choices and whether several may be picked.
#[derive(Debug, Clone, PartialEq)]
pub struct Question {
    pub header: String,
    pub text: String,
    pub options: Vec<QuestionOption>,
    pub multi_select: bool,
}

/// The CLI's request: one to four questions to ask in order. `input` is the tool's input as
/// the CLI sent it, for the adapter to send back with the answers added.
#[derive(Clone, PartialEq)]
pub struct QuestionRequest {
    pub id: String,
    pub questions: Vec<Question>,
    pub input: ToolInput,
}

impl std::fmt::Debug for QuestionRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("QuestionRequest").field("id", &self.id).finish_non_exhaustive()
    }
}

/// The person's answer to one question.
#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    /// The labels chosen (one for a single choice) and, when they typed one, the "Other" text.
    Picked { labels: Vec<String>, other: Option<String> },
    /// The person skipped the questions.
    Declined,
    /// Nobody could be asked.
    NobodyThere,
}

impl Answer {
    /// One chosen label.
    pub fn label(label: &str) -> Self {
        Self::Picked { labels: vec![label.to_string()], other: None }
    }

    /// Only a typed "Other" text.
    pub fn other(text: &str) -> Self {
        Self::Picked { labels: Vec::new(), other: Some(text.to_string()) }
    }

    /// The answer as the one text sent for its question; `None` when nothing was picked.
    fn text(&self) -> Option<String> {
        let Self::Picked { labels, other } = self else { return None };
        let other = other.as_deref().map(str::trim).filter(|t| !t.is_empty());
        let parts: Vec<&str> = labels.iter().map(String::as_str).chain(other).collect();
        (!parts.is_empty()).then(|| parts.join(JOIN))
    }
}

/// What the CLI is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// Every question answered: `(question text, answer)` in the order asked.
    Answered(Vec<(String, String)>),
    /// The tool call is refused, with the reason the model reads.
    Declined(&'static str),
}

/// The reply for `answers` (one per question, in order). Any question left unanswered,
/// skipped or not asked makes the whole call declined: half an answer would mislead the model.
pub fn reply(req: &QuestionRequest, answers: &[Answer]) -> Reply {
    if req.questions.is_empty() {
        return Reply::Declined(MALFORMED);
    }
    if answers.iter().any(|a| matches!(a, Answer::NobodyThere)) {
        return Reply::Declined(NOBODY_THERE);
    }
    let texts: Vec<Option<String>> = req.questions.iter().enumerate().map(|(i, _)| answers.get(i).and_then(Answer::text)).collect();
    if texts.iter().any(Option::is_none) {
        return Reply::Declined(DECLINED);
    }
    Reply::Answered(req.questions.iter().zip(texts).filter_map(|(q, t)| Some((q.text.clone(), t?))).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn question(text: &str, multi: bool) -> Question {
        let option = |label: &str| QuestionOption { label: label.into(), description: String::new() };
        Question { header: "H".into(), text: text.into(), options: vec![option("A"), option("B")], multi_select: multi }
    }

    fn request(questions: Vec<Question>) -> QuestionRequest {
        QuestionRequest { id: "r".into(), questions, input: ToolInput::default() }
    }

    #[test]
    fn a_single_choice_is_its_label_under_the_question_text() {
        let req = request(vec![question("Which?", false)]);
        assert_eq!(reply(&req, &[Answer::label("B")]), Reply::Answered(vec![("Which?".into(), "B".into())]));
    }

    #[test]
    fn labels_and_other_text_are_joined_with_a_comma() {
        let req = request(vec![question("Which?", true)]);
        let both = Answer::Picked { labels: vec!["A".into(), "B".into()], other: Some(" mine ".into()) };
        assert_eq!(reply(&req, &[both]), Reply::Answered(vec![("Which?".into(), "A, B, mine".into())]));
        assert_eq!(reply(&req, &[Answer::other("just this")]), Reply::Answered(vec![("Which?".into(), "just this".into())]));
    }

    #[test]
    fn questions_are_answered_in_the_order_asked() {
        let req = request(vec![question("One?", false), question("Two?", false)]);
        assert_eq!(
            reply(&req, &[Answer::label("A"), Answer::other("x")]),
            Reply::Answered(vec![("One?".into(), "A".into()), ("Two?".into(), "x".into())])
        );
    }

    #[test]
    fn a_skipped_missing_or_empty_answer_declines_the_whole_call() {
        let req = request(vec![question("One?", false), question("Two?", false)]);
        assert_eq!(reply(&req, &[Answer::label("A"), Answer::Declined]), Reply::Declined(DECLINED));
        assert_eq!(reply(&req, &[Answer::label("A")]), Reply::Declined(DECLINED));
        assert_eq!(reply(&req, &[Answer::label("A"), Answer::Picked { labels: vec![], other: Some("  ".into()) }]), Reply::Declined(DECLINED));
    }

    #[test]
    fn nobody_there_and_an_empty_request_say_why() {
        let req = request(vec![question("One?", false)]);
        assert_eq!(reply(&req, &[Answer::NobodyThere]), Reply::Declined(NOBODY_THERE));
        assert_eq!(reply(&request(vec![]), &[]), Reply::Declined(MALFORMED));
    }
}
