//! A worker the person can pilot from jev-code: the approver that puts a tool call the rules
//! would refuse to the person watching, and what a message, a stop or a restart does to its run.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use jev_backend::{Approver, Decision, PermissionRequest};

use crate::application::ports::{Pilot, Records};
use crate::domain::worker_pilot::PilotQuestion;
use crate::domain::worker_step::WorkerStep;

/// How often the inbox and an awaited answer are looked at.
pub(super) const LOOK_EVERY: Duration = Duration::from_millis(250);
/// A question stands this long after the person stops watching; then the rule answers.
const UNWATCHED_GRACE: Duration = Duration::from_secs(30);

/// Answers the person gave, by question number, until the question that waits takes its own.
pub(super) type Answers = Arc<Mutex<HashMap<u64, bool>>>;

/// The worker's rules first; what they refuse goes to the person when they are watching.
pub(super) struct PilotedApprover {
    pub rules: Arc<dyn Approver>,
    pub pilot: Arc<dyn Pilot>,
    pub records: Option<Arc<dyn Records>>,
    pub id: String,
    pub answers: Answers,
    pub asked: AtomicU64,
}

impl PilotedApprover {
    fn note(&self, text: String) {
        if let Some(r) = &self.records {
            r.note_step(&self.id, &WorkerStep::Note(text).capped());
        }
    }

    fn answer(&self, number: u64) -> Option<bool> {
        self.answers.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&number)
    }

    async fn ask(&self, req: &PermissionRequest, refused: Decision) -> Decision {
        let number = self.asked.fetch_add(1, Ordering::SeqCst) + 1;
        let detail = req.summary.lines().next().unwrap_or_default().to_string();
        let question = PilotQuestion { number, tool: req.tool.clone(), detail };
        self.pilot.ask(&self.id, &question);
        self.note(format!("asked you: {}", question.summary()));
        let mut unwatched_since: Option<Instant> = None;
        let decision = loop {
            if let Some(allow) = self.answer(number) {
                self.note(if allow { "you allowed it".into() } else { "you said no".into() });
                break if allow { Decision::Allow } else { Decision::Deny { reason: "The person watching you said no to this call. Do it another way, or finish without it and say what is left.".into() } };
            }
            if self.pilot.watched(&self.id) {
                unwatched_since = None;
            } else if unwatched_since.get_or_insert_with(Instant::now).elapsed() >= UNWATCHED_GRACE {
                self.note("you left the worker, so its rules answered: no".into());
                break refused;
            }
            tokio::time::sleep(LOOK_EVERY).await;
        };
        self.pilot.clear_question(&self.id);
        decision
    }
}

impl Approver for PilotedApprover {
    fn decide<'a>(&'a self, req: &'a PermissionRequest) -> Pin<Box<dyn Future<Output = Decision> + Send + 'a>> {
        Box::pin(async move {
            let ruled = self.rules.decide(req).await;
            if matches!(ruled, Decision::Deny { .. }) && self.pilot.watched(&self.id) {
                return self.ask(req, ruled).await;
            }
            ruled
        })
    }

    fn withdrawn(&self, req: &PermissionRequest) {
        self.pilot.clear_question(&self.id);
        self.rules.withdrawn(req);
    }
}
