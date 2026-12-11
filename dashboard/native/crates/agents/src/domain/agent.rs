//! An agent: one running coding session, from the desktop or a terminal, and what it is
//! doing now. Pure values; time arrives as already-measured seconds.

/// Identifies an agent for as long as it runs.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct AgentId(pub u32);

/// Where the agent was started. A terminal agent can be watched but not steered from here.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Origin {
    /// Started in Flashboard: it can be answered, approved, stopped and retried here.
    Desktop,
    /// Started from `jev-code` in a terminal: watch only.
    Terminal,
}

/// The one state an agent is in, which decides its mark, its group and its colour.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AgentState {
    /// Waiting on the person: a question or an approval.
    WaitingForYou(Ask),
    /// Running a step.
    Working,
    /// Exited or errored, with the reason.
    Stopped {
        /// Why it stopped, in a few words ("codex usage limit · pinned").
        reason: String,
    },
}

impl AgentState {
    /// True while it waits on the person.
    pub fn is_waiting(&self) -> bool {
        matches!(self, Self::WaitingForYou(_))
    }

    /// True when it stopped because its turn finished well: nothing went wrong, so it is
    /// shown as done, not as a failure to retry.
    pub fn is_done(&self) -> bool {
        matches!(self, Self::Stopped { reason } if reason == super::wording::DONE)
    }
}

/// What a waiting agent asks the person.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Ask {
    /// A question with suggested answers.
    Question(Question),
    /// A command or change that needs approval before it runs.
    Approval(Approval),
}

/// A question the agent asks, with the choices it suggests.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Question {
    /// The question, in full.
    pub text: String,
    /// The suggested answers, in order (the first is the one it recommends).
    pub choices: Vec<String>,
    /// The short form the rail shows ("release as 1.41.0?").
    pub short: String,
    /// Context on the right of the card ("CHANGELOG updated · nothing committed").
    pub note: String,
}

/// A command waiting for approval.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Approval {
    /// The whole command.
    pub command: String,
    /// The short form the rail and board cards show ("rm -rf ~/.local/opt/…").
    pub short: String,
    /// The part of `command` that destroys or overwrites something, shown in alert.
    pub destructive: Option<String>,
    /// What it would do and why it had to ask.
    pub explanation: String,
    /// Why approval is needed, on the right of the card ("Auto mode · outside the workspace").
    pub policy: String,
    /// Whether "Always allow this command" is offered.
    pub can_always: bool,
    /// What the call would do: run a command, change a file or read one.
    pub verb: Verb,
}

/// The verb of a step: what the agent did.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Verb {
    /// Read files or state.
    Read,
    /// Changed files.
    Edit,
    /// Ran a command.
    Run,
}

impl Verb {
    /// What an approval for a call of this kind says the agent wants ("wants to edit a file").
    pub fn wants(self) -> &'static str {
        match self {
            Self::Read => "wants to read a file",
            Self::Edit => "wants to edit a file",
            Self::Run => "wants to run a command",
        }
    }

    /// The approval button that stops asking for calls like this one.
    pub fn always(self) -> &'static str {
        match self {
            Self::Read => "Always allow reading",
            Self::Edit => "Always allow edits",
            Self::Run => "Always allow this command",
        }
    }

    /// The word shown in a step row.
    pub fn label(self) -> &'static str {
        match self {
            Self::Read => "Read",
            Self::Edit => "Edit",
            Self::Run => "Run",
        }
    }
}

/// How a step ended, or that it has not yet.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StepResult {
    /// Finished well.
    Done,
    /// Failed.
    Failed,
    /// Still running.
    Running,
    /// Waits on the person (the step an ask belongs to).
    Waiting,
}

/// How a step's detail is set.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Detail {
    /// A short description, muted ("NEXT.md · 3 files").
    Plain,
    /// A file or files it changed, as a link (italic, underlined).
    Link,
    /// A command or path, in mono.
    Code,
}

/// One step of a turn.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Step {
    /// What kind of step.
    pub verb: Verb,
    /// What it acted on.
    pub detail: String,
    /// How `detail` is set.
    pub kind: Detail,
    /// Lines added and removed, for an edit.
    pub lines: Option<(u32, u32)>,
    /// How it ended.
    pub result: StepResult,
}

/// The command the agent runs or ran, shown in a shell box.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Shell {
    /// The command line, without the prompt.
    pub command: String,
    /// "running", or its outcome ("✓ 2,914 tests · 4m 02s").
    pub outcome: String,
    /// True when it finished well (the outcome is set in added).
    pub passed: bool,
}

/// A piece of the agent's latest turn, in the order it happened.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Block {
    /// Step rows.
    Steps(Vec<Step>),
    /// A command in a shell box.
    Shell(Shell),
    /// A paragraph: spans of text, some of them literal (set in mono).
    Prose(Vec<Span>),
    /// A table; the first column is literal.
    Table {
        /// Column headers.
        headers: Vec<String>,
        /// Rows of cells.
        rows: Vec<Vec<String>>,
    },
}

/// A run of text in prose.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Span {
    /// The text.
    pub text: String,
    /// True for code, paths and commands.
    pub literal: bool,
}

impl Span {
    /// Plain text.
    pub fn text(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            literal: false,
        }
    }

    /// Code, a path or a command.
    pub fn code(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            literal: true,
        }
    }
}

/// One running agent.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Agent {
    /// Its identity.
    pub id: AgentId,
    /// What it works on (the session's title).
    pub title: String,
    /// The provider answering ("Claude", "Codex", "DeepSeek").
    pub provider: String,
    /// The model ("Sonnet 5.5", "gpt-5.5", "v4").
    pub model: String,
    /// The repository folder's name.
    pub repo: String,
    /// Where it was started.
    pub origin: Origin,
    /// True for the chat open in the middle column.
    pub here: bool,
    /// Its state.
    pub state: AgentState,
    /// Seconds since its turn started.
    pub elapsed_secs: u64,
    /// Seconds since it started waiting on the person, when it does.
    pub waiting_secs: u64,
    /// Steps taken in this turn.
    pub step_count: u32,
    /// Its latest actions, oldest first, each a command or a short line in mono (the board
    /// card's last steps and the rail's "what it is doing").
    pub recent: Vec<Step>,
    /// What it is doing, in one or two lines ("Waiting on the release workflow run…").
    pub summary: String,
    /// Its latest turn: steps, commands and what it said.
    pub turn: Vec<Block>,
}

impl Agent {
    /// The provider and model together, as the peek meta and chat meta say them.
    pub fn provider_model(&self) -> String {
        format!("{} {}", self.provider, self.model)
    }
}
