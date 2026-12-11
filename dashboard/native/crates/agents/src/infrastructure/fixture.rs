//! The six agents of the Waffle design frames, as an in-memory source that can also be
//! steered. Used for `--fixture design`, the screenshot comparison and the tests.

use std::cell::RefCell;
use std::rc::Rc;

use crate::application::ports::{AgentControl, AgentSource, Decision, Delivered};
use crate::domain::agent::{
    Agent, AgentId, AgentState, Approval, Ask, Block, Detail, Origin, Question, Shell, Span, Step,
    StepResult, Verb,
};

/// "Fix fullscreen escape": Codex waits for approval to run `rm -rf`.
pub const FIX_FULLSCREEN: AgentId = AgentId(1);
/// "Add uninstall commands across product": DeepSeek asks a question.
pub const UNINSTALL: AgentId = AgentId(2);
/// "Review NEXT.md Phase 0 progress": Claude, working, the chat open here.
pub const REVIEW_NEXT: AgentId = AgentId(3);
/// "Review and merge status of open PRs": DeepSeek, working in a terminal.
pub const REVIEW_PRS: AgentId = AgentId(4);
/// "Release latest main": Claude, working in a terminal.
pub const RELEASE: AgentId = AgentId(5);
/// "Review PR 1128 search feedback": Codex, stopped on its usage limit.
pub const SEARCH_FEEDBACK: AgentId = AgentId(6);

/// The answer typed in the uninstall question's composer in the design frames.
const UNINSTALL_DRAFT: &str = "Commit it, release tomorrow with the escape fix";

/// The design's agents, shared between clones so a clone can be the source while another
/// steers.
#[derive(Clone, Debug)]
pub struct DesignFixture {
    agents: Rc<RefCell<Vec<Agent>>>,
}

impl Default for DesignFixture {
    fn default() -> Self {
        Self::new()
    }
}

impl DesignFixture {
    /// The six agents as the frames show them.
    pub fn new() -> Self {
        Self {
            agents: Rc::new(RefCell::new(design_agents())),
        }
    }

    fn update(&self, id: AgentId, change: impl FnOnce(&mut Agent)) {
        if let Some(agent) = self.agents.borrow_mut().iter_mut().find(|agent| agent.id == id) {
            change(agent);
        }
    }
}

impl AgentSource for DesignFixture {
    fn agents(&self) -> Vec<Agent> {
        self.agents.borrow().clone()
    }

    fn saved_draft(&self, id: AgentId) -> Option<String> {
        (id == UNINSTALL).then(|| UNINSTALL_DRAFT.to_owned())
    }
}

impl AgentControl for DesignFixture {
    fn answer(&mut self, id: AgentId, text: &str) -> Delivered {
        self.update(id, |agent| {
            if agent.state.is_waiting() {
                agent.state = AgentState::Working;
                agent.waiting_secs = 0;
                agent.summary = format!("You answered: {text}");
            }
        });
        Delivered::Sent
    }

    fn decide(&mut self, id: AgentId, decision: Decision, note: &str) -> Delivered {
        self.update(id, |agent| {
            if !matches!(agent.state, AgentState::WaitingForYou(Ask::Approval(_))) {
                return;
            }
            agent.state = AgentState::Working;
            agent.waiting_secs = 0;
            agent.summary = match (decision, note.is_empty()) {
                (Decision::Deny, true) => "You denied the command.".to_owned(),
                (Decision::Deny, false) => format!("You denied the command: {note}"),
                (Decision::AllowOnce | Decision::AllowAlways, _) => "You allowed the command.".to_owned(),
            };
        });
        Delivered::Sent
    }

    fn stop(&mut self, id: AgentId) {
        self.update(id, |agent| {
            agent.state = AgentState::Stopped {
                reason: "stopped by you".to_owned(),
            };
        });
    }

    fn retry_on_auto(&mut self, id: AgentId) {
        self.update(id, |agent| {
            agent.state = AgentState::Working;
            agent.summary = "Running again with routing on Auto.".to_owned();
        });
    }
}

fn step(verb: Verb, detail: &str, kind: Detail, result: StepResult) -> Step {
    Step {
        verb,
        detail: detail.to_owned(),
        kind,
        lines: None,
        result,
    }
}

fn edit(detail: &str, added: u32, removed: u32) -> Step {
    Step {
        lines: Some((added, removed)),
        ..step(Verb::Edit, detail, Detail::Link, StepResult::Done)
    }
}

fn recent(verb: Verb, text: &str, result: StepResult) -> Step {
    step(verb, text, Detail::Code, result)
}

fn base(id: AgentId, title: &str, provider: &str, model: &str, repo: &str) -> Agent {
    Agent {
        id,
        title: title.to_owned(),
        provider: provider.to_owned(),
        model: model.to_owned(),
        repo: repo.to_owned(),
        origin: Origin::Desktop,
        here: false,
        state: AgentState::Working,
        elapsed_secs: 0,
        waiting_secs: 0,
        step_count: 0,
        recent: Vec::new(),
        summary: String::new(),
        turn: Vec::new(),
    }
}

/// The agents of frames 01 to 06.
pub fn design_agents() -> Vec<Agent> {
    use StepResult::{Done, Failed, Running};
    vec![
        Agent {
            state: AgentState::WaitingForYou(Ask::Approval(Approval {
                command: "rm -rf ~/.local/opt/lunagraph/Lunagraph.AppImage && cp dist/linux-unpacked/Lunagraph.AppImage ~/.local/opt/lunagraph/".to_owned(),
                short: "rm -rf ~/.local/opt/…".to_owned(),
                destructive: Some("rm -rf ~/.local/opt/lunagraph/Lunagraph.AppImage".to_owned()),
                explanation: "Deletes 1 file (184 MB) outside the workspace. Auto mode only allows changes inside lunagraph/, so it asked.".to_owned(),
                policy: "Auto mode · outside the workspace".to_owned(),
                can_always: true,
                verb: Verb::Run,
            })),
            elapsed_secs: 552,
            waiting_secs: 540,
            step_count: 41,
            recent: vec![
                recent(Verb::Run, "ls -la ~/.local/opt/lunagraph", Done),
                recent(Verb::Run, "git status --short", Done),
            ],
            summary: "Wants to delete the Dec 6 AppImage and reinstall from dist/ so the escape test runs the new build.".to_owned(),
            turn: vec![
                Block::Prose(vec![
                    Span::text("The escape test keeps launching the old build. The installed AppImage in "),
                    Span::code("~/.local/opt/lunagraph"),
                    Span::text(" is from Dec 6, so I want to delete it and reinstall from "),
                    Span::code("dist/"),
                    Span::text("."),
                ]),
                Block::Steps(vec![
                    step(Verb::Run, "python3 .context/desktop-test/escape-test3.cjs", Detail::Code, Failed),
                    step(Verb::Run, "ls -la ~/.local/opt/lunagraph", Detail::Code, Done),
                    step(Verb::Read, "git status · 1 changed file", Detail::Plain, Done),
                ]),
            ],
            ..base(FIX_FULLSCREEN, "Fix fullscreen escape", "Codex", "gpt-5.5", "lunagraph")
        },
        Agent {
            state: AgentState::WaitingForYou(Ask::Question(Question {
                text: "Should I commit and release it as jev-code 1.41.0, or commit now and release with the next batch?".to_owned(),
                choices: vec!["Release 1.41.0".to_owned(), "Commit only".to_owned(), "Show the full diff".to_owned()],
                short: "release as 1.41.0?".to_owned(),
                note: "CHANGELOG updated · nothing committed".to_owned(),
            })),
            elapsed_secs: 401,
            waiting_secs: 120,
            step_count: 27,
            recent: vec![
                recent(Verb::Run, "scripts/check.sh", Done),
                recent(Verb::Edit, "Edit CHANGELOG.md +1", Done),
            ],
            summary: "All four installers now take --uninstall. Full check passed. Commit and release as jev-code 1.41.0?".to_owned(),
            turn: vec![
                Block::Steps(vec![edit("scripts/install.sh · 3 more files", 31, 2)]),
                Block::Shell(Shell {
                    command: "scripts/check.sh".to_owned(),
                    outcome: "✓ 2,914 tests · 4m 02s".to_owned(),
                    passed: true,
                }),
                Block::Prose(vec![
                    Span::text("I added "),
                    Span::code("--uninstall"),
                    Span::text(" to every installer and checked each one on a clean machine image."),
                ]),
                Block::Table {
                    headers: vec!["Installer".to_owned(), "Removes".to_owned(), "Tested on".to_owned()],
                    rows: vec![
                        vec!["install.sh".to_owned(), "binary, desktop entry, 6 icons, autostart".to_owned(), "Ubuntu 24.04, Fedora 42".to_owned()],
                        vec!["install-flashboard.sh".to_owned(), ".deb / .rpm or the portable copy".to_owned(), "Ubuntu, Fedora, macOS 15".to_owned()],
                        vec!["install-flashboard.ps1".to_owned(), "NSIS or MSI uninstaller, leftovers".to_owned(), "Windows 11".to_owned()],
                    ],
                },
            ],
            ..base(UNINSTALL, "Add uninstall commands across product", "DeepSeek", "v4", "jev-router")
        },
        Agent {
            here: true,
            elapsed_secs: 840,
            step_count: 6,
            recent: vec![
                recent(Verb::Run, "git pull -q --ff-only", Done),
                recent(Verb::Run, "gh release list --limit 2", Done),
                recent(Verb::Run, "timeout 590 gh run watch", Running),
            ],
            summary: "Waiting on the release workflow run before tagging.".to_owned(),
            turn: vec![
                Block::Steps(vec![
                    step(Verb::Read, "NEXT.md · 3 files", Detail::Plain, Done),
                    edit("crates/session/…/audit.rs", 18, 3),
                ]),
                Block::Shell(Shell {
                    command: "timeout 590 gh run watch".to_owned(),
                    outcome: "running".to_owned(),
                    passed: false,
                }),
                Block::Prose(vec![
                    Span::text("Each turn in the log now carries a "),
                    Span::code("conversation"),
                    Span::text(" number that stays the same across provider switches, failovers and /resume."),
                ]),
            ],
            ..base(REVIEW_NEXT, "Review NEXT.md Phase 0 progress", "Claude", "Sonnet 5.5", "jev-router")
        },
        Agent {
            origin: Origin::Terminal,
            elapsed_secs: 1980,
            step_count: 16,
            recent: vec![
                recent(Verb::Run, "gh pr view 1129 --json body", Done),
                recent(Verb::Run, "gh pr comment 1129 --body …", Done),
                recent(Verb::Run, "gh pr checks 1129 --watch", Running),
            ],
            summary: "Commented on PR 1129, removed the stale AppImage, now watching its checks.".to_owned(),
            turn: vec![Block::Shell(Shell {
                command: "gh pr checks 1129 --watch".to_owned(),
                outcome: "running".to_owned(),
                passed: false,
            })],
            ..base(REVIEW_PRS, "Review and merge status of open PRs", "DeepSeek", "v4", "lunagraph")
        },
        Agent {
            origin: Origin::Terminal,
            elapsed_secs: 240,
            step_count: 4,
            recent: vec![
                recent(Verb::Run, "git log --oneline v1.40.0..HEAD", Done),
                recent(Verb::Edit, "Edit Cargo.toml +2 -2", Done),
                recent(Verb::Edit, "Edit CHANGELOG.md", Running),
            ],
            summary: "Bumped Cargo.toml to 1.41.0, moving Unreleased under the new heading.".to_owned(),
            ..base(RELEASE, "Release latest main", "Claude", "Sonnet 5.5", "jev-router")
        },
        Agent {
            state: AgentState::Stopped {
                reason: "codex usage limit · pinned".to_owned(),
            },
            elapsed_secs: 360,
            step_count: 4,
            recent: vec![recent(Verb::Run, "gh pr diff 1128", Done)],
            summary: "Codex hit its 5-hour limit. The model is pinned, so it didn't fail over.".to_owned(),
            ..base(SEARCH_FEEDBACK, "Review PR 1128 search feedback", "Codex", "gpt-5.5", "lunagraph")
        },
    ]
}
