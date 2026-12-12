//! The phone page's JSON, both ways. The domain's types never meet serde: these mirror them
//! and convert at the edge.

use flashboard_agents::domain::agent::AgentId;
use serde::{Deserialize, Serialize};

use crate::domain::answer::{Outcome, PhoneAnswer, PhoneReply};
use crate::domain::pairing::Offer;
use crate::domain::view::{AskKey, PhoneAsk, PhoneView};

/// The shape's version.
const VERSION: u32 = 1;

/// `GET /api/state`.
#[derive(Serialize)]
pub struct State<'a> {
    v: u32,
    host: &'a str,
    generation: u64,
    waiting: Vec<Waiting<'a>>,
    working: Vec<Working<'a>>,
}

#[derive(Serialize)]
struct Waiting<'a> {
    agent: u32,
    key: &'a str,
    title: &'a str,
    provider: &'a str,
    model: &'a str,
    repo: &'a str,
    terminal: bool,
    waiting_secs: u64,
    steps: u32,
    summary: &'a str,
    ask: Ask<'a>,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Ask<'a> {
    Approval { command: &'a str, destructive: Option<&'a str>, explanation: &'a str, policy: &'a str },
    Question { text: &'a str, choices: &'a [String] },
}

#[derive(Serialize)]
struct Working<'a> {
    title: &'a str,
    provider: &'a str,
    elapsed_secs: u64,
}

impl<'a> State<'a> {
    /// The view `view` at `generation`, from the computer named `host`.
    pub fn of(host: &'a str, generation: u64, view: &'a PhoneView) -> Self {
        Self {
            v: VERSION,
            host,
            generation,
            waiting: view
                .waiting
                .iter()
                .map(|w| Waiting {
                    agent: w.agent.0,
                    key: &w.key.0,
                    title: &w.title,
                    provider: &w.provider,
                    model: &w.model,
                    repo: &w.repo,
                    terminal: w.terminal,
                    waiting_secs: w.waiting_secs,
                    steps: w.steps,
                    summary: &w.summary,
                    ask: match &w.ask {
                        PhoneAsk::Approval { command, destructive, explanation, policy } => Ask::Approval { command, destructive: destructive.as_deref(), explanation, policy },
                        PhoneAsk::Question { text, choices } => Ask::Question { text, choices },
                    },
                })
                .collect(),
            working: view.working.iter().map(|w| Working { title: &w.title, provider: &w.provider, elapsed_secs: w.elapsed_secs }).collect(),
        }
    }
}

/// `POST /api/pair`: the secret from the QR code's link, or the typed code.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pair {
    #[serde(default)]
    secret: Option<String>,
    #[serde(default)]
    code: Option<String>,
}

impl Pair {
    /// What it offers; `None` when it offers nothing.
    pub fn offer(self) -> Option<Offer> {
        match (self.secret, self.code) {
            (Some(secret), _) => Some(Offer::Secret(secret)),
            (None, Some(code)) => Some(Offer::Code(code)),
            (None, None) => None,
        }
    }
}

/// The pairing's answer (the token itself goes in the cookie).
#[derive(Serialize)]
pub struct Paired {
    /// Always true: the phone is paired. Its token travels only in the cookie, never in a
    /// body the page's script can read.
    pub paired: bool,
}

/// `POST /api/answer`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Answer {
    agent: u32,
    key: String,
    reply: Reply,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Reply {
    AllowOnce,
    Deny {
        #[serde(default)]
        note: String,
    },
    Answer {
        text: String,
    },
}

impl From<Answer> for PhoneAnswer {
    fn from(answer: Answer) -> Self {
        let reply = match answer.reply {
            Reply::AllowOnce => PhoneReply::AllowOnce,
            Reply::Deny { note } => PhoneReply::Deny { note },
            Reply::Answer { text } => PhoneReply::Answer { text },
        };
        Self { agent: AgentId(answer.agent), key: AskKey(answer.key), reply }
    }
}

/// What became of an answer.
#[derive(Serialize)]
pub struct Answered {
    outcome: &'static str,
}

impl From<Outcome> for Answered {
    fn from(outcome: Outcome) -> Self {
        let outcome = match outcome {
            Outcome::Sent => "sent",
            Outcome::AnsweredInTerminal => "answered_in_terminal",
            Outcome::AnsweredElsewhere => "answered_elsewhere",
            Outcome::TurnEnded => "turn_ended",
            Outcome::Refused => "refused",
        };
        Self { outcome }
    }
}

/// A refusal.
#[derive(Serialize)]
pub struct Failed {
    /// Why, in one word the page knows.
    pub error: &'static str,
}
