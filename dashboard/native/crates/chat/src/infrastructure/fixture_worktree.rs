//! The design's samples of worktrees, rewind, fork and the reroute note (`WorktreesRewind.tsx`):
//! the sessions its frames draw, and an adapter that answers the three ports over them. A
//! rewind or a fork changes the sample transcript as the real thing would, so the screen can
//! be driven without a repository.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use changes::application::worktrees::{Merged, WorktreeError};
use changes::domain::worktree::{Behind, Choosing, MenuAction, Merge, MergeChoice, Phase, Where, WorktreeView};

use super::fixture::{at, design_thoughts, dark_mode, eight_turns, exited, route, run};
use crate::application::worktree::{Done, Frame, Notes, Rewind, WorktreeActions, WorktreeHome};
use crate::domain::reroute::{Cause, Offer, Reroute, SetAside, Then};
use crate::domain::rewind::{Forked, Kept, Plan, RewindError, Rewound, Undone};
use crate::domain::transcript::{Message, Outcome, PlanShare, Reply, ReplyState, SessionHead, SessionId, Step, Transcript, Turn, TurnId};

/// The branch the samples work on.
const BRANCH: &str = "feat/dark-mode-toggle-settings";
/// Where its worktree lives, as the ⋯ menu shows it.
const PATH: &str = "~/.local/state/jev-router/worktrees/jev-switch/dark-mode-toggle-settings";
/// The fork's title.
const FORK_TITLE: &str = "Dark-mode toggle in Settings (fork)";

fn answered(seconds: u64, percent: u8, provider: &str, thoughts: u32) -> ReplyState {
    ReplyState::Done(Outcome::Answered { worked: Duration::from_secs(seconds), plan: Some(PlanShare { percent, provider: provider.into(), window: "5-hour".into() }), thoughts })
}

/// The transcript a frame draws.
pub fn transcript(frame: Frame) -> Transcript {
    match frame {
        Frame::Branch | Frame::Menu | Frame::Merge | Frame::MergeBehind | Frame::Multi | Frame::MultiMenu | Frame::MultiMerge | Frame::MultiMergeBehind => dark_mode(false),
        Frame::New | Frame::MultiNew => Transcript::new(SessionHead { id: SessionId(9), title: None, started: None, folder: "~/src/jev-switch".into() }),
        Frame::Tools | Frame::Outline => design_turns(),
        Frame::Preview | Frame::PreviewOutside => {
            // The bar leaves room for the end of turn 3 only: its command is left out.
            let all = design_turns();
            let mut turns = all.turns().to_vec();
            if let Some(reply) = turns[2].reply.as_mut() {
                reply.steps.clear();
            }
            Transcript::with_turns(all.head().clone(), turns)
        }
        Frame::Done => truncated(&design_turns(), 3),
        Frame::Fork => {
            let base = truncated(&design_turns(), 3);
            let head = SessionHead { id: SessionId(10), title: Some(FORK_TITLE.into()), started: Some(at(15, 12)), folder: "~/src/jev-switch".into() };
            Transcript::with_turns(head, base.turns().to_vec())
        }
        Frame::Undo => {
            let all = design_turns();
            Transcript::with_turns(all.head().clone(), all.turns()[3..4].to_vec())
        }
        Frame::Reroute | Frame::RerouteOpen => rerouted(false),
        Frame::RerouteKept => rerouted(true),
    }
}

fn truncated(all: &Transcript, turns: usize) -> Transcript {
    Transcript::with_turns(all.head().clone(), all.turns().iter().take(turns).cloned().collect())
}

/// The outline's eight turns, as `WorktreesRewind.tsx` words turns 3 to 5.
fn design_turns() -> Transcript {
    let base = eight_turns();
    let mut turns = base.turns().to_vec();
    let claude = |when, steps: Vec<Step>, body: &str, state| Reply { provider: "Claude".into(), model: "Sonnet 5.5".into(), at: when, steps, body: body.to_owned(), state, suggestions: Vec::new(), thoughts: design_thoughts(2) };
    turns[2].reply = Some(claude(
        at(14, 32),
        vec![route("Claude", "Sonnet 5.5", "run checks · 90% sure"), run("pnpm test", exited(1, 34_000))],
        "Two snapshot tests fail: the Settings snapshots still show the old radio buttons. Everything else passes, 214 tests.",
        answered(41, 1, "Claude", 2),
    ));
    turns[3].reply = Some(claude(
        at(14, 39),
        vec![
            route("Claude", "Sonnet 5.5", "bug fix · 90% sure"),
            Step::Edit { path: "src/app.html".into(), added: 6, removed: 0 },
            Step::Edit { path: "src/lib/theme.ts".into(), added: 11, removed: 4 },
            run("pnpm test --filter theme", exited(0, 2100)),
        ],
        "The theme now loads before the first paint. A small inline script in app.html reads the saved choice and sets the class on the page, so the wrong theme never flashes.",
        answered(51, 1, "Claude", 2),
    ));
    turns[4].reply = Some(Reply {
        provider: "Codex".into(),
        model: "gpt-6.1-sol".into(),
        at: at(14, 47),
        steps: vec![route("Codex", "gpt-6.1-sol", "test fix · 84% sure"), Step::Edit { path: "2 snapshot files".into(), added: 22, removed: 30 }],
        body: String::new(),
        state: ReplyState::Done(Outcome::Answered { worked: Duration::ZERO, plan: None, thoughts: 0 }),
        suggestions: Vec::new(),
        thoughts: Vec::new(),
    });
    Transcript::with_turns(base.head().clone(), turns)
}

/// "Add a dark-mode toggle … Use mode-watcher": Codex had no network, so Claude took the turn;
/// or, with `kept`, nobody else could and Codex's answer stands.
fn rerouted(kept: bool) -> Transcript {
    let head = SessionHead { id: SessionId(2), title: Some("Dark-mode toggle in Settings".into()), started: Some(at(14, 18)), folder: "~/src/jev-switch".into() };
    let ask = Message { text: "Add a dark-mode toggle to the Settings page. Use mode-watcher for the system setting.".into(), at: at(14, 18) };
    let aside = SetAside {
        label: "CODEX · GPT-6.1-SOL · 2:18 PM · SET ASIDE".into(),
        text: "I can't install the dependency: my sandbox blocks network access, so `pnpm add mode-watcher` fails with “could not resolve host”. You could run it yourself and I'll continue.".into(),
    };
    let reply = if kept {
        let note = Reroute::new("Codex", Cause::NoNetwork, Then::PinnedOnly).with_offer(Offer { provider: "Claude".into(), command: Some("pnpm add mode-watcher".into()) });
        Reply {
            provider: "Codex".into(),
            model: "gpt-6.1-sol".into(),
            at: at(14, 18),
            steps: vec![route("Codex", "gpt-6.1-sol", "feature change · 86% sure"), Step::Reroute(note)],
            body: aside.text.clone(),
            state: answered(9, 1, "Codex", 2),
            suggestions: Vec::new(),
            thoughts: design_thoughts(2),
        }
    } else {
        let note = Reroute::new("Codex", Cause::NoNetwork, Then::TookOver("Claude".into())).with_aside(aside).with_spent(Duration::from_secs(9));
        Reply {
            provider: "Claude".into(),
            model: "Sonnet 5.5".into(),
            at: at(14, 19),
            steps: vec![
                route("Codex", "gpt-6.1-sol", "feature change · 86% sure"),
                Step::Reroute(note),
                route("Claude", "Sonnet 5.5", "took over from Codex"),
                run("pnpm add mode-watcher", exited(0, 3200)),
                Step::Edit { path: "src/screens/Settings.svelte".into(), added: 14, removed: 2 },
                run("pnpm test --filter settings", exited(0, 1400)),
            ],
            body: "Settings now has a Theme control with System, Light and Dark. System follows your OS through mode-watcher, and the choice survives restarts. All 12 settings tests pass.".to_owned(),
            state: answered(52, 2, "Claude", 3),
            suggestions: Vec::new(),
            thoughts: design_thoughts(3),
        }
    };
    Transcript::with_turns(head, vec![Turn { id: TurnId(1), ask, reply: Some(reply) }])
}

/// What the rewind took out, to bring back.
#[derive(Default)]
struct Remembered {
    removed: Vec<Turn>,
    notes: Notes,
    choice: Where,
    bring: bool,
}

/// The samples behind the worktree, rewind and merge ports.
#[derive(Clone)]
pub struct SampleWorktree {
    frame: Option<Frame>,
    transcript: Rc<RefCell<Arc<Transcript>>>,
    state: Rc<RefCell<Remembered>>,
}

impl SampleWorktree {
    /// The samples for `frame` (the plain scenarios have none), over the conversation the feed
    /// shows.
    pub fn new(frame: Option<Frame>, transcript: Rc<RefCell<Arc<Transcript>>>) -> Self {
        let mut state = Remembered::default();
        match frame {
            Some(Frame::Done) => {
                state.removed = design_turns().turns()[3..].to_vec();
                state.notes.rewound = Some(Rewound { turns: 5, at: "3:12 PM".into(), files: 4, restorable: true });
            }
            Some(Frame::Fork) => {
                state.notes.forked = Some(Forked { from: "Dark-mode toggle in Settings".into(), before: Some(4), at: "2:38 PM".into(), own_worktree: true });
            }
            Some(Frame::Undo) => {
                state.notes.undone = Some(Undone { at: "3:14 PM".into(), files: vec!["src/app.html".into(), "src/lib/theme.ts".into()] });
            }
            Some(Frame::New) => state.bring = true,
            _ => {}
        }
        Self { frame, transcript, state: Rc::new(RefCell::new(state)) }
    }

    fn turns(&self) -> usize {
        self.transcript.borrow().turns().len()
    }
}

fn view(phase: Phase) -> WorktreeView {
    WorktreeView { branch: BRANCH.into(), base: "main".into(), path: PATH.into(), added: 20, removed: 2, phase }
}

impl WorktreeHome for SampleWorktree {
    fn view(&self) -> Option<WorktreeView> {
        match self.frame? {
            Frame::New | Frame::MultiNew => None,
            Frame::MergeBehind => Some(view(Phase::Behind { commits: 2, uncommitted: 2, moved: 3, file: "Settings.svelte".into() })),
            Frame::Fork => Some(WorktreeView { branch: format!("{BRANCH}-fork"), added: 14, removed: 2, phase: Phase::Forked { from: BRANCH.into(), before: 4 }, ..view(Phase::NoGit) }),
            _ => Some(view(Phase::Working { commits: 1, unpushed: 1, uncommitted: 2 })),
        }
    }

    fn choosing(&self) -> Option<Choosing> {
        (self.frame == Some(Frame::New)).then(|| {
            let state = self.state.borrow();
            Choosing { choice: state.choice, base: "main".into(), bring: Some((3, state.bring)) }
        })
    }

    fn choose(&self, choice: Where) {
        self.state.borrow_mut().choice = choice;
    }

    fn toggle_bring(&self) {
        let mut state = self.state.borrow_mut();
        state.bring = !state.bring;
    }

    fn merge_sheet(&self) -> Option<Merge> {
        let behind = (self.frame == Some(Frame::MergeBehind)).then(|| Behind { moved: 3, file: "src/screens/Settings.svelte".into() });
        Some(Merge { branch: BRANCH.into(), base: "main".into(), folder: "~/src/jev-switch".into(), commits: 1, uncommitted: 2, behind, ready: changes::domain::worktree::FolderCheck::Clear, remove_after: true, choice: MergeChoice::Merge })
    }

    fn path(&self) -> Option<PathBuf> {
        Some(PathBuf::from("/home/r/.local/state/jev-router/worktrees/jev-switch/dark-mode-toggle-settings"))
    }

    fn supports(&self, _: MenuAction) -> bool {
        true
    }
}

fn ready<T: Send + 'static, E: Send + 'static>(result: Result<T, E>) -> Done<T, E> {
    Box::pin(std::future::ready(result))
}

impl WorktreeActions for SampleWorktree {
    fn merge(&self, choice: MergeChoice, remove: bool) -> Done<Merged, WorktreeError> {
        ready(Ok(match choice {
            MergeChoice::PullRequest => Merged::Pushed { url: None },
            _ => Merged::Landed { removed: remove },
        }))
    }

    fn remove(&self) -> Done<(), WorktreeError> {
        ready(Ok(()))
    }

    fn recreate(&self) -> Done<(), WorktreeError> {
        ready(Ok(()))
    }
}

impl Rewind for SampleWorktree {
    fn plan(&self, turn: usize) -> Result<Plan, RewindError> {
        let all = self.turns();
        if turn >= all {
            return Err(RewindError::NoSuchTurn);
        }
        let mut files = vec!["src/app.html".to_owned(), "src/lib/theme.ts".to_owned(), "src/screens/Settings.svelte".to_owned(), "CHANGELOG.md".to_owned()];
        files.truncate(4);
        let kept = if self.frame == Some(Frame::PreviewOutside) { vec![Kept { path: "CHANGELOG.md".into(), at: "3:09 PM".into() }] } else { Vec::new() };
        Ok(Plan { turn: turn + 1, last: all, at: "2:38 PM".into(), files, kept, running: None, committed: None })
    }

    fn rewind(&self, turn: usize) -> Done<Rewound, RewindError> {
        let mut shared = self.transcript.borrow_mut();
        let all = shared.turns().to_vec();
        if turn >= all.len() {
            return ready(Err(RewindError::NoSuchTurn));
        }
        let rewound = Rewound { turns: all.len() - turn, at: "3:12 PM".into(), files: 4, restorable: true };
        let mut state = self.state.borrow_mut();
        state.removed = all[turn..].to_vec();
        state.notes = Notes { rewound: Some(rewound.clone()), ..Notes::default() };
        *shared = Arc::new(Transcript::with_turns(shared.head().clone(), all[..turn].to_vec()));
        ready(Ok(rewound))
    }

    fn restore(&self) -> Done<(), RewindError> {
        let mut shared = self.transcript.borrow_mut();
        let mut state = self.state.borrow_mut();
        let mut turns = shared.turns().to_vec();
        turns.append(&mut state.removed);
        state.notes.rewound = None;
        *shared = Arc::new(Transcript::with_turns(shared.head().clone(), turns));
        ready(Ok(()))
    }

    fn fork(&self, turn: Option<usize>) -> Done<SessionId, RewindError> {
        let mut shared = self.transcript.borrow_mut();
        let keep = turn.unwrap_or(shared.turns().len());
        let head = SessionHead { id: SessionId(10), title: Some(format!("{} (fork)", shared.title()).into()), started: Some(at(15, 12)), folder: shared.head().folder.clone() };
        let from = shared.title().to_owned();
        let turns = shared.turns().iter().take(keep).cloned().collect();
        *shared = Arc::new(Transcript::with_turns(head, turns));
        self.state.borrow_mut().notes = Notes { forked: Some(Forked { from, before: turn.map(|n| n + 1), at: "2:38 PM".into(), own_worktree: true }), ..Notes::default() };
        ready(Ok(SessionId(10)))
    }

    fn undo(&self) -> Done<Undone, RewindError> {
        let undone = Undone { at: "3:14 PM".into(), files: vec!["src/app.html".into(), "src/lib/theme.ts".into()] };
        self.state.borrow_mut().notes.undone = Some(undone.clone());
        ready(Ok(undone))
    }

    fn redo(&self) -> Done<(), RewindError> {
        self.state.borrow_mut().notes.undone = None;
        ready(Ok(()))
    }

    fn can_rewind(&self) -> bool {
        true
    }

    fn can_undo(&self) -> bool {
        matches!(self.frame, Some(Frame::Undo)) && self.state.borrow().notes.undone.is_none() || self.frame == Some(Frame::Undo)
    }

    fn notes(&self) -> Notes {
        self.state.borrow().notes.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(frame: Frame) -> SampleWorktree {
        SampleWorktree::new(Some(frame), Rc::new(RefCell::new(Arc::new(transcript(frame)))))
    }

    #[test]
    fn every_frame_has_a_transcript() {
        for (frame, _) in Frame::ALL {
            let _ = transcript(frame);
        }
        assert_eq!(transcript(Frame::Done).turns().len(), 3);
        assert_eq!(transcript(Frame::Tools).turns().len(), 8);
    }

    #[test]
    fn rewinding_takes_the_turns_out_and_restore_brings_them_back() {
        let sample = sample(Frame::Preview);
        let plan = sample.plan(3).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((plan.turn, plan.last), (4, 8));
        let done = futures_lite_block(sample.rewind(3)).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(done.turns, 5);
        assert_eq!(sample.turns(), 3);
        assert!(sample.notes().rewound.is_some());
        futures_lite_block(sample.restore()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(sample.turns(), 8);
        assert!(sample.notes().rewound.is_none());
    }

    #[test]
    fn a_file_you_changed_since_is_kept_in_the_outside_frame() {
        let plan = sample(Frame::PreviewOutside).plan(3).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(plan.going_back().len(), 3);
    }

    /// Runs a future that is already ready.
    fn futures_lite_block<T>(future: Done<T, RewindError>) -> Result<T, RewindError> {
        use std::task::{Context, Poll, Waker};
        let mut future = future;
        match future.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(result) => result,
            Poll::Pending => Err(RewindError::Failed("pending".into())),
        }
    }
}
