//! One turn shown to the editor: the route and any failover as visible message text, the
//! answer as it streams, tools as tool calls, and approvals as the editor's own questions.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};

use jev_embed::{Answer, Decision, Event, Failover, NoRouteInfo, Offer, PermissionRequest, RouteFacts, Settled, TurnReport, TurnStatus, Ui, PIECE_BREAK};

use super::peer::Peer;
use super::wire::{AskPermission, Outcome, PermissionOption, TextContent, ToolCall, ToolContent, ToolKind, ToolStatus, Update};

const ALLOW: &str = "allow";
const ALWAYS: &str = "always";
const REJECT: &str = "reject";

/// A tool call waiting for its result. Results carry no id, so they close the oldest.
struct OpenTool {
    id: String,
    delegates: bool,
}

pub struct AcpUi {
    peer: Peer,
    session_id: String,
    dir: PathBuf,
    open: VecDeque<OpenTool>,
    asked: HashMap<String, String>,
    tools: u64,
    answered: bool,
    broke: bool,
    streamed: bool,
    told_why: bool,
}

impl AcpUi {
    pub fn new(peer: Peer, session_id: String, dir: PathBuf) -> Self {
        Self { peer, session_id, dir, open: VecDeque::new(), asked: HashMap::new(), tools: 0, answered: false, broke: false, streamed: false, told_why: false }
    }

    fn update(&self, update: Update) {
        self.peer.update(&self.session_id, update);
    }

    /// A line of jev's own, visible in the conversation.
    fn say(&mut self, line: &str) {
        let lead = if self.answered { PIECE_BREAK } else { "" };
        self.update(Update::AgentMessageChunk { content: TextContent::new(format!("{lead}[jev] {line}{PIECE_BREAK}")) });
        self.broke = false;
    }

    fn aside(&self, text: &str) {
        self.update(Update::AgentThoughtChunk { content: TextContent::new(text) });
    }

    fn answer(&mut self, chunk: &str) {
        let lead = if self.broke { PIECE_BREAK } else { "" };
        self.update(Update::AgentMessageChunk { content: TextContent::new(format!("{lead}{chunk}")) });
        self.answered = true;
        self.broke = false;
    }

    fn new_tool_id(&mut self) -> String {
        self.tools += 1;
        format!("tool-{}", self.tools)
    }

    /// A subagent's own calls arrive as tool calls but their results never do, so while a
    /// delegating call is open they are shown already done instead of waiting in the queue.
    fn start_tool(&mut self, summary: &str) {
        let name = summary.split_whitespace().next().unwrap_or_default();
        let delegates = matches!(name, "Task" | "Agent");
        let nested = !delegates && self.open.iter().any(|t| t.delegates);
        let id = self.new_tool_id();
        if !nested {
            self.open.push_back(OpenTool { id: id.clone(), delegates });
        }
        self.broke = self.answered;
        self.update(Update::ToolCall(ToolCall {
            tool_call_id: id,
            title: Some(summary.to_string()),
            kind: Some(kind_of(name)),
            status: Some(if nested { ToolStatus::Completed } else { ToolStatus::InProgress }),
            content: Vec::new(),
        }));
    }

    fn set_status(&self, id: String, status: ToolStatus) {
        self.update(Update::ToolCallUpdate(ToolCall { tool_call_id: id, status: Some(status), ..ToolCall::default() }));
    }

    fn end_tool(&mut self, ok: bool, text: &str) {
        let Some(id) = self.open.pop_front().map(|t| t.id) else { return };
        let status = if ok { ToolStatus::Completed } else { ToolStatus::Failed };
        let preview: String = text.chars().take(2000).collect();
        let content = if ok || preview.is_empty() { Vec::new() } else { vec![ToolContent::Content { content: TextContent::new(preview) }] };
        self.update(Update::ToolCallUpdate(ToolCall { tool_call_id: id, status: Some(status), content, ..ToolCall::default() }));
    }

    fn show_edit(&mut self, path: &str, removed: &[String], added: &[String]) {
        let Some(id) = self.open.back().map(|t| t.id.clone()) else { return };
        let diff = ToolContent::Diff {
            path: self.dir.join(Path::new(path)).to_string_lossy().into_owned(),
            old_text: (!removed.is_empty()).then(|| removed.join("\n")),
            new_text: added.join("\n"),
        };
        self.update(Update::ToolCallUpdate(ToolCall { tool_call_id: id, content: vec![diff], ..ToolCall::default() }));
    }

    /// The editor put files back since the last turn.
    pub fn rolled_back(&mut self, files: &[String]) {
        if !files.is_empty() {
            self.say(&format!("rolled back since the last turn: {}; starting fresh provider sessions", files.join(", ")));
        }
    }

    /// After the engine returns: close what is still open and say anything not yet shown.
    pub fn finish(&mut self, report: &TurnReport) {
        while !self.open.is_empty() {
            self.end_tool(report.status == TurnStatus::Answered, "");
        }
        if report.status == TurnStatus::Answered {
            if !self.answered && !report.text.is_empty() {
                self.answer(&report.text);
            }
        } else if report.status != TurnStatus::Cancelled && !self.told_why && !report.message.is_empty() {
            self.say(&report.message);
        }
    }
}

fn kind_of(tool: &str) -> ToolKind {
    match tool.to_ascii_lowercase().as_str() {
        "read" => ToolKind::Read,
        "edit" | "write" | "multiedit" | "notebookedit" | "apply_patch" => ToolKind::Edit,
        "grep" | "glob" => ToolKind::Search,
        "bash" | "shell" => ToolKind::Execute,
        "webfetch" | "websearch" => ToolKind::Fetch,
        _ => ToolKind::Other,
    }
}

/// What the editor's choice means. Anything not offered is a refusal, never an approval.
fn decision(outcome: &Outcome, may_always: bool) -> Option<Decision> {
    match outcome {
        Outcome::Selected { option_id } if option_id == ALLOW => Some(Decision::Allow),
        Outcome::Selected { option_id } if option_id == ALWAYS && may_always => Some(Decision::AllowAlways),
        Outcome::Selected { .. } | Outcome::Unknown => Some(Decision::Deny { reason: "Denied in the editor".to_string() }),
        Outcome::Cancelled => None,
    }
}

impl Ui for AcpUi {
    fn route(&mut self, line: &str) {
        self.say(line);
    }

    fn route_facts(&mut self, facts: &RouteFacts) {
        self.say(&format!("{} {} · {}", facts.provider, facts.model, facts.reason));
    }

    fn event(&mut self, e: &Event) {
        match e {
            Event::TextDelta(chunk) => {
                self.answer(chunk);
                self.streamed = true;
            }
            Event::Text(text) => {
                if !self.streamed {
                    self.answer(text);
                }
                self.streamed = false;
                self.broke = self.answered;
            }
            Event::Thinking(text) | Event::Hint(text) => self.aside(text),
            Event::Tool(summary) => self.start_tool(summary),
            Event::ToolResult { ok, text, .. } => self.end_tool(*ok, text),
            Event::Edit { path, removed, added } => self.show_edit(path, removed, added),
            Event::Failed { message } => self.aside(message),
            Event::Finished(_)
            | Event::Plan(_)
            | Event::ModelSwap(_)
            | Event::Steered(_)
            | Event::PermissionRequest(_)
            | Event::ElicitationRequest(_)
            | Event::PermissionWithdrawn { .. } => {}
        }
    }

    fn note(&mut self, line: &str) {
        self.aside(line);
    }

    fn failover(&mut self, f: &Failover) {
        while !self.open.is_empty() {
            self.end_tool(false, "");
        }
        self.told_why = !f.will_retry;
        self.streamed = false;
        let stale = if self.answered { " The text above came from the attempt that failed." } else { "" };
        self.say(&format!("{}{stale}", f.text));
        self.answered = false;
    }

    fn no_route(&mut self, _info: &NoRouteInfo, text: &str) {
        self.told_why = true;
        self.say(text);
    }

    fn ask_permission(&mut self, req: &PermissionRequest, offer: &Offer) -> Answer {
        let may_always = offer.is_ok();
        let mut options = vec![PermissionOption { option_id: ALLOW, name: "Allow".to_string(), kind: "allow_once" }];
        if let Ok(always) = offer {
            options.push(PermissionOption { option_id: ALWAYS, name: always.label(), kind: "allow_always" });
        }
        options.push(PermissionOption { option_id: REJECT, name: "Reject".to_string(), kind: "reject_once" });
        let id = match self.open.back() {
            Some(tool) => tool.id.clone(),
            None => self.new_tool_id(),
        };
        self.asked.insert(req.id.clone(), id.clone());
        let tool_call = ToolCall {
            tool_call_id: id,
            title: Some(format!("{}: {}", req.tool, req.summary)),
            kind: Some(kind_of(&req.tool)),
            status: Some(ToolStatus::Pending),
            content: Vec::new(),
        };
        let reply = self.peer.ask(AskPermission { session_id: self.session_id.clone(), tool_call, options });
        Box::pin(async move { reply.await.ok().and_then(|outcome| decision(&outcome, may_always)) })
    }

    fn permission_settled(&mut self, req: &PermissionRequest, settled: &Settled) {
        if let Settled::NotSaved(e) = settled {
            self.aside(&format!("{e}; allowed this once, nothing was saved"));
        }
        let Some(id) = self.asked.remove(&req.id) else { return };
        let allowed = matches!(settled, Settled::Allowed | Settled::Remembered(_) | Settled::NotSaved(_));
        let status = match (self.open.iter().any(|t| t.id == id), allowed) {
            (true, _) => ToolStatus::InProgress,
            (false, true) => ToolStatus::Completed,
            (false, false) => ToolStatus::Failed,
        };
        self.set_status(id, status);
    }

    fn permission_withdrawn(&mut self, req: &PermissionRequest) {
        if let Some(id) = self.asked.remove(&req.id) {
            if !self.open.iter().any(|t| t.id == id) {
                self.set_status(id, ToolStatus::Failed);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc;

    fn ui() -> (AcpUi, mpsc::UnboundedReceiver<String>) {
        let (tx, rx) = mpsc::unbounded_channel();
        (AcpUi::new(Peer::new(tx), "s1".to_string(), PathBuf::from("/work")), rx)
    }

    fn drain(rx: &mut mpsc::UnboundedReceiver<String>) -> Vec<String> {
        std::iter::from_fn(|| rx.try_recv().ok()).collect()
    }

    #[test]
    fn a_whole_text_event_is_not_repeated_after_its_deltas() {
        let (mut ui, mut rx) = ui();
        ui.event(&Event::TextDelta("hel".into()));
        ui.event(&Event::TextDelta("lo".into()));
        ui.event(&Event::Text("hello".into()));
        assert_eq!(drain(&mut rx).len(), 2);
        ui.event(&Event::Text("bye".into()));
        let lines = drain(&mut rx);
        assert!(lines.len() == 1 && lines[0].contains(r"\n\nbye"), "{lines:?}");
    }

    #[test]
    fn a_tool_call_is_opened_shown_its_edit_and_closed() {
        let (mut ui, mut rx) = ui();
        ui.event(&Event::Tool("Edit calc.py".into()));
        ui.event(&Event::Edit { path: "calc.py".into(), removed: vec!["a - b".into()], added: vec!["a + b".into()] });
        ui.event(&Event::ToolResult { ok: true, text: "done".into(), exit: None });
        let lines = drain(&mut rx);
        assert!(lines[0].contains(r#""sessionUpdate":"tool_call""#) && lines[0].contains(r#""kind":"edit""#), "{lines:?}");
        assert!(lines[1].contains(r#""path":"/work/calc.py""#) && lines[1].contains(r#""oldText":"a - b""#), "{lines:?}");
        assert!(lines[2].contains(r#""status":"completed""#), "{lines:?}");
    }

    #[test]
    fn a_subagents_calls_do_not_steal_the_results_of_later_tools() {
        let (mut ui, mut rx) = ui();
        let done = |ui: &mut AcpUi, ok| ui.event(&Event::ToolResult { ok, text: "x".into(), exit: None });
        ui.event(&Event::Tool("Task look around".into()));
        ui.event(&Event::Tool("Read a.rs".into()));
        done(&mut ui, true);
        ui.event(&Event::Tool("Bash cargo test".into()));
        done(&mut ui, false);
        let lines = drain(&mut rx);
        assert!(lines[1].contains(r#""status":"completed""#), "{lines:?}");
        assert!(lines[2].contains(r#""toolCallId":"tool-1""#), "{lines:?}");
        assert!(lines[4].contains(r#""toolCallId":"tool-3""#) && lines[4].contains(r#""status":"failed""#), "{lines:?}");
    }

    #[test]
    fn only_an_offered_choice_approves_and_a_cancel_stops() {
        let pick = |id: &str| Outcome::Selected { option_id: id.into() };
        assert_eq!(decision(&pick(ALLOW), false), Some(Decision::Allow));
        assert_eq!(decision(&pick(ALWAYS), true), Some(Decision::AllowAlways));
        for refused in [pick(ALWAYS), pick(REJECT), pick("yes"), Outcome::Unknown] {
            assert!(matches!(decision(&refused, false), Some(Decision::Deny { .. })), "{refused:?}");
        }
        assert_eq!(decision(&Outcome::Cancelled, true), None);
    }
}
