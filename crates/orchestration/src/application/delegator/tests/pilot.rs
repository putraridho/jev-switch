//! Piloting a running worker: a stop ends it with nothing kept, a message to a CLI that cannot
//! take one mid-turn restarts it with the message, and a refused tool call goes to the person
//! watching.

use std::collections::VecDeque;
use std::sync::atomic::AtomicBool;

use jev_backend::{Approver, Decision, PermissionRequest};

use super::*;
use crate::application::delegator::piloted::{Answers, PilotedApprover};
use crate::application::ports::Pilot;
use crate::domain::worker_pilot::{PilotMessage, PilotQuestion};

/// Hands out what a test queued, once, from the first look on.
#[derive(Default)]
struct FakePilot {
    queued: Mutex<VecDeque<PilotMessage>>,
    watched: AtomicBool,
    asked: Mutex<Vec<PilotQuestion>>,
    cleared: AtomicUsize,
    finished: Mutex<Vec<String>>,
}

impl Pilot for FakePilot {
    fn take(&self, _id: &str) -> Vec<PilotMessage> {
        self.queued.lock().unwrap().drain(..).collect()
    }
    fn watched(&self, _id: &str) -> bool {
        self.watched.load(Ordering::SeqCst)
    }
    fn ask(&self, _id: &str, q: &PilotQuestion) {
        self.asked.lock().unwrap().push(q.clone());
    }
    fn clear_question(&self, _id: &str) {
        self.cleared.fetch_add(1, Ordering::SeqCst);
    }
    fn finish(&self, id: &str) {
        self.finished.lock().unwrap().push(id.to_string());
    }
}

fn piloted(r: Rig, pilot: &Arc<FakePilot>) -> Rig {
    Rig { d: r.d.with_pilot(pilot.clone()).with_idle_timeout(Duration::from_secs(30)), ..r }
}

#[tokio::test]
async fn a_stopped_worker_ends_without_a_retry_and_keeps_nothing() {
    let pilot = Arc::new(FakePilot::default());
    pilot.queued.lock().unwrap().push_back(PilotMessage::Stop);
    let r = piloted(rig(&[Claude, Codex], TaskType::Feature), &pilot);
    r.scripts.lock().unwrap().insert(Claude, "sleep 5");
    r.scripts.lock().unwrap().insert(Codex, "sleep 5");
    let started = Instant::now();
    let out = r.d.delegate(brief("x")).await;
    assert!(started.elapsed() < Duration::from_secs(4), "the turn was cut, not waited out");
    assert!(!out.ok);
    assert!(out.error.as_deref().is_some_and(|e| e.contains("stopped") && e.contains("nothing of its work was kept")), "{:?}", out.error);
    assert_eq!(r.started.lock().unwrap().len(), 1, "no other model was tried");
    assert_eq!(r.wt.removed.lock().unwrap().len(), 1, "its worktree went");
    assert_eq!(pilot.finished.lock().unwrap().len(), 1, "its inbox went");
}

#[tokio::test]
async fn a_message_restarts_a_worker_that_cannot_take_one_mid_turn() {
    let marker = std::env::temp_dir().join(format!("jev-pilot-restart-{}", std::process::id()));
    let _ = std::fs::remove_file(&marker);
    let script: &'static str = Box::leak(
        format!("if [ -e '{m}' ]; then printf 'TOOL:Edit a.rs\\nFIN:redone\\n'; else touch '{m}'; sleep 5; fi", m = marker.display()).into_boxed_str(),
    );
    let pilot = Arc::new(FakePilot::default());
    pilot.queued.lock().unwrap().push_back(PilotMessage::Say("use the old parser".into()));
    let r = piloted(rig(&[Grok], TaskType::Feature), &pilot);
    r.scripts.lock().unwrap().insert(Grok, script);
    let out = r.d.delegate(brief("fix the importer")).await;
    let _ = std::fs::remove_file(&marker);
    assert!(out.ok, "{:?}", out.error);
    let started = r.started.lock().unwrap().clone();
    assert_eq!(started.len(), 2, "one cut turn, one fresh one");
    assert_eq!(started[0].2, started[1].2, "in the same worktree");
    let again = &started[1].3;
    assert!(again.contains("fix the importer") && again.contains("stopped part way") && again.ends_with("use the old parser"), "{again}");
}

fn bash(command: &str) -> PermissionRequest {
    PermissionRequest { id: "1".into(), tool: "Bash".into(), summary: command.into(), input: Default::default(), blocked_path: None }
}

fn approver(pilot: &Arc<FakePilot>, answers: &Answers) -> PilotedApprover {
    PilotedApprover { rules: Arc::new(jev_backend::NoApprover), pilot: pilot.clone(), records: None, id: "w1-1".into(), answers: answers.clone(), asked: AtomicU64::new(0) }
}

#[tokio::test]
async fn a_refused_call_goes_to_the_person_watching_and_their_answer_stands() {
    let pilot = Arc::new(FakePilot::default());
    let answers: Answers = Arc::default();
    let a = approver(&pilot, &answers);
    assert!(matches!(a.decide(&bash("rm -rf target")).await, Decision::Deny { .. }), "nobody watching: the rule answers");
    assert!(pilot.asked.lock().unwrap().is_empty());

    pilot.watched.store(true, Ordering::SeqCst);
    let req = bash("rm -rf target");
    let decided = a.decide(&req);
    let answer = async {
        while pilot.asked.lock().unwrap().is_empty() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let q = pilot.asked.lock().unwrap()[0].clone();
        assert_eq!((q.number, q.tool.as_str(), q.detail.as_str()), (1, "Bash", "rm -rf target"));
        answers.lock().unwrap().insert(q.number, true);
    };
    let (decision, ()) = tokio::join!(decided, answer);
    assert_eq!(decision, Decision::Allow);
    assert!(pilot.cleared.load(Ordering::SeqCst) >= 1, "the question came off the screen");

    let decided = a.decide(&req);
    let answer = async {
        while pilot.asked.lock().unwrap().len() < 2 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        answers.lock().unwrap().insert(2, false);
    };
    let (decision, ()) = tokio::join!(decided, answer);
    assert!(matches!(decision, Decision::Deny { reason } if reason.contains("said no")));
}
