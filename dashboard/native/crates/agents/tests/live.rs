//! The live source over recorded samples: a jev-code state folder (`fixtures/state`) and a
//! desktop chat service's state (`fixtures/chat-state.json`).

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use flashboard_agents::application::ports::{AgentControl, AgentSource, Decision, Delivered};
use flashboard_agents::domain::agent::{Agent, AgentState, Ask, Detail, Origin, StepResult, Verb};
use flashboard_agents::infrastructure::live::{DesktopChats, LiveAgents, Liveness};
use jev_chat_core::ipc::{ChatEvent, ChatSessionState};
use tokio::sync::broadcast;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// The recorded processes: jev-code 4242 and the worker server 5150 run; 31337 crashed.
struct Recorded;

impl Liveness for Recorded {
    fn alive(&self, pid: u32, _: Option<u64>) -> bool {
        matches!(pid, 4242 | 5150)
    }
}

/// Waits for the terminal thread's first poll.
fn settled(live: &LiveAgents, count: usize) -> Vec<Agent> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let agents = live.agents();
        if agents.len() >= count || Instant::now() > deadline {
            return agents;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn the_state_folder_reads_as_terminal_agents() {
    let live = LiveAgents::start_with(Some(fixtures().join("state")), None, Box::new(Recorded));
    let agents = settled(&live, 2);
    let titles: Vec<&str> = agents.iter().map(|a| a.title.as_str()).collect();
    assert_eq!(titles, ["Release latest main", "Review and merge status of open PRs"], "the crashed turn, the done worker and the corrupt record are left out");
    assert!(agents.iter().all(|a| a.origin == Origin::Terminal && a.state == AgentState::Working));

    let turn = &agents[0];
    assert_eq!((turn.provider.as_str(), turn.repo.as_str()), ("jev-code", "jev-router"));

    let worker = &agents[1];
    assert_eq!((worker.provider.as_str(), worker.model.as_str(), worker.repo.as_str()), ("DeepSeek", "deepseek-v4", "lunagraph"));
    assert_eq!(worker.step_count, 16, "the activity file's count");
    assert_eq!(worker.summary, "PR 1129 still ships the stale Lunagraph.AppImage; commenting.", "plain text");
    let recent: Vec<(Verb, &str, StepResult)> = worker.recent.iter().map(|s| (s.verb, s.detail.as_str(), s.result)).collect();
    assert_eq!(
        recent,
        [
            (Verb::Run, "gh pr comment 1129 --body …", StepResult::Done),
            (Verb::Edit, ".github/workflows/release.yml", StepResult::Failed),
            (Verb::Run, "gh pr checks 1129 --watch", StepResult::Running),
        ]
    );
    assert!(worker.recent.iter().all(|s| s.kind == Detail::Code));
    assert_eq!(worker.turn.len(), 3, "steps, what it said, steps");
    assert!(worker.elapsed_secs > 0, "the clock runs from the record's creation");
}

/// A chat service that answers with the recorded state and logs every call.
struct Recording {
    state: Mutex<ChatSessionState>,
    events: broadcast::Sender<ChatEvent>,
    calls: Mutex<Vec<String>>,
}

impl DesktopChats for Recording {
    fn state(&self) -> ChatSessionState {
        self.state.lock().unwrap().clone()
    }
    fn subscribe(&self) -> broadcast::Receiver<ChatEvent> {
        self.events.subscribe()
    }
    fn show(&self, chat_id: u32) -> bool {
        self.calls.lock().unwrap().push(format!("show {chat_id}"));
        false
    }
    fn settle(&self, request_id: &str, decision: Decision) -> bool {
        self.calls.lock().unwrap().push(format!("settle {request_id} {decision:?}"));
        self.state.lock().unwrap().pending_permission = None;
        true
    }
    fn cancel(&self) {
        self.calls.lock().unwrap().push("cancel".into());
    }
    fn send(&self, prompt: String) {
        self.calls.lock().unwrap().push(format!("send {prompt}"));
    }
    fn send_on_auto(&self, prompt: String) {
        self.calls.lock().unwrap().push(format!("auto {prompt}"));
    }
}

#[test]
fn the_chat_service_reads_as_desktop_agents_and_is_steered_through_it() {
    let text = std::fs::read_to_string(fixtures().join("chat-state.json")).unwrap();
    let state: ChatSessionState = serde_json::from_str(&text).unwrap();
    let chats = Arc::new(Recording { state: Mutex::new(state), events: broadcast::channel(8).0, calls: Mutex::new(Vec::new()) });
    let mut live = LiveAgents::start(None, Some(chats.clone()));
    let agents = live.agents();
    let [behind, front] = agents.as_slice() else { panic!("{agents:#?}") };

    assert_eq!((behind.title.as_str(), behind.state.clone(), behind.here), ("Add uninstall commands across product", AgentState::Working, false));

    assert!(front.here && front.origin == Origin::Desktop);
    assert_eq!((front.title.as_str(), front.provider.as_str(), front.model.as_str(), front.repo.as_str()), ("Fix fullscreen escape", "Codex", "gpt-5.5", "lunagraph"));
    let AgentState::WaitingForYou(Ask::Approval(approval)) = &front.state else { panic!("{:?}", front.state) };
    assert_eq!(approval.destructive.as_deref(), Some("rm -rf ~/.local/opt/lunagraph/Lunagraph.AppImage"));
    assert_eq!(approval.policy, "Auto mode · outside the workspace");
    assert!(approval.can_always && approval.short.ends_with('…'));
    assert_eq!(front.step_count, 3);
    let edit = &front.recent[2];
    assert_eq!((edit.verb, edit.detail.as_str(), edit.lines), (Verb::Edit, "src/main/window.ts", Some((2, 1))));

    live.decide(front.id, Decision::AllowOnce, "");
    live.stop(behind.id);
    assert_eq!(*chats.calls.lock().unwrap(), ["settle perm-17 AllowOnce", "show 1"], "a chat that can't come forward is not stopped");
    let after = live.agents();
    assert_eq!(after.iter().find(|a| a.id == front.id).map(|a| a.state.clone()), Some(AgentState::Working));
}

/// Waits until `check` holds, for at most five seconds.
#[cfg(target_os = "linux")]
fn eventually(mut check: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if check() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    false
}

#[cfg(target_os = "linux")]
#[test]
fn a_real_turn_shows_while_its_process_runs_and_goes_when_it_ends() {
    let state = std::env::temp_dir().join(format!("flashboard-agents-live-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&state);
    std::fs::create_dir_all(&state).unwrap();
    let mut child = std::process::Command::new("sleep").arg("30").spawn().unwrap();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
    let marker = format!(r#"{{"pid":{},"started_ms":{now},"project":"/src/jev-router","prompt":"Fix the parser"}}"#, child.id());
    std::fs::write(state.join(format!("inflight-{}.json", child.id())), marker).unwrap();

    let live = LiveAgents::start(Some(state.clone()), None);
    assert!(eventually(|| live.agents().iter().any(|a| a.title == "Fix the parser")), "the running turn shows");
    let seen = live.generation();
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(eventually(|| live.agents().is_empty()), "the ended process's turn goes, marker or not");
    assert!(live.generation() > seen);
    let _ = std::fs::remove_dir_all(&state);
}

/// A copy of the recorded state folder, to add files to.
fn state_copy(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("flashboard-live-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("asks")).unwrap();
    for entry in std::fs::read_dir(fixtures().join("state")).unwrap().flatten() {
        if entry.path().is_file() {
            std::fs::copy(entry.path(), dir.join(entry.file_name())).unwrap();
        }
    }
    dir
}

#[test]
fn a_terminal_turns_posted_question_waits_and_is_answered_from_here() {
    let state = state_copy("ask");
    std::fs::write(state.join("asks/4242-1.json"), r#"{"v":1,"pid":4242,"n":1,"asked_ms":1,"kind":"approval","tool":"Bash","summary":"rm -rf ~/.local/opt/lunagraph","mode":"auto","blocked_path":"/home/u/.local/opt","always":null}"#).unwrap();
    let mut live = LiveAgents::start_with(Some(state.clone()), None, Box::new(Recorded));
    let agents = settled(&live, 1);
    let turn = agents.iter().find(|a| a.title == "Release latest main").expect("the turn");
    let AgentState::WaitingForYou(Ask::Approval(approval)) = &turn.state else { panic!("{:?}", turn.state) };
    assert_eq!(approval.command, "rm -rf ~/.local/opt/lunagraph");
    assert_eq!(approval.policy, "Auto mode · outside the workspace");
    assert!(!approval.can_always);
    assert_eq!(live.decide(turn.id, Decision::Deny, "move it to /tmp"), Delivered::Sent);
    let answer = std::fs::read_to_string(state.join("asks/4242-1.answer.json")).unwrap();
    assert_eq!(answer, r#"{"answer":"deny","v":1,"note":"move it to /tmp"}"#);
    assert_eq!(live.decide(turn.id, Decision::AllowOnce, ""), Delivered::AlreadyAnswered { in_terminal: false }, "the first answer is the only one");
    let _ = std::fs::remove_dir_all(&state);
}
