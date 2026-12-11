//! What the Workspace pages need from outside: reading Chat's folder's MCP servers, skills and
//! permission rules, and changing them. Both ports block (they read and write files, start
//! processes); the screen calls them on the background executor, never on the UI thread.

use std::sync::Arc;

use crate::domain::mcp::{AddTo as ServerTo, Source, State};
use crate::domain::permissions::Rule;
use crate::domain::skills::AddTo as SkillTo;
use crate::domain::workspace::{Catalog, Places};

/// Why a read or a change didn't happen.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Refused {
    /// This source only reads; the change has to be made in the file.
    ReadOnly,
    /// It failed, and the sentence that says why.
    Failed(String),
}

impl Refused {
    /// The sentence shown above the page.
    pub fn words(&self) -> String {
        match self {
            Self::ReadOnly => "Flashboard only reads these files for now. Make the change in the file, then press Reload.".into(),
            Self::Failed(why) => why.clone(),
        }
    }
}

/// Reading what Chat's folder holds.
pub trait WorkspaceSource: Send + Sync {
    /// The home folder and Chat's folder.
    fn places(&self) -> Places;

    /// Reads every server, skill and rule (and checks each server). Blocks.
    fn load(&self) -> Result<Catalog, Refused>;

    /// The text of the `SKILL.md` at `path` (a folder holding one, or the file). Blocks.
    fn read_skill(&self, path: &str) -> Result<String, Refused>;
}

/// A new MCP server.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NewServer {
    /// Its name.
    pub name: String,
    /// The URL or the command.
    pub target: String,
    /// Where it goes.
    pub to: ServerTo,
    /// Its environment.
    pub env: Vec<(String, String)>,
}

/// A change to what Chat's folder holds. On refusal nothing changes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Change {
    /// Adds a server.
    AddServer(NewServer),
    /// Starts the provider's sign-in for an HTTP server (it opens the browser and returns at
    /// once; the person then presses "I've signed in" and the server is checked again).
    SignIn {
        /// Its name.
        name: Arc<str>,
        /// Where it is defined.
        source: Source,
    },
    /// Takes the server out of the file that defines it.
    RemoveServer {
        /// Its name.
        name: Arc<str>,
        /// Where it is defined.
        source: Source,
    },
    /// Copies the skill at `from` into `to`.
    AddSkill {
        /// The folder or `SKILL.md` it comes from.
        from: String,
        /// Its name.
        name: String,
        /// Where it goes.
        to: SkillTo,
    },
    /// Moves the skill's folder to the trash.
    RemoveSkill(Arc<str>),
    /// Offers the skill to models, or stops.
    SetSkill {
        /// Its name.
        name: Arc<str>,
        /// Offered.
        on: bool,
    },
    /// Saves a rule in the project's local settings.
    AddRule(Rule),
    /// Takes a rule out.
    RemoveRule(Arc<str>),
}

/// Changing what Chat's folder holds, and checking a server again.
pub trait WorkspaceEditor: Send + Sync {
    /// Applies `change`. Blocks.
    fn apply(&self, change: Change) -> Result<(), Refused>;

    /// Checks the server named `name` again (Retry, "I've signed in") and says where it stands. Blocks.
    fn check(&self, name: &str) -> Result<State, Refused>;
}

/// The Workspace pages' ports, handed over together.
#[derive(Clone)]
pub struct WorkspacePorts {
    /// Reading.
    pub source: Arc<dyn WorkspaceSource>,
    /// Changing.
    pub editor: Arc<dyn WorkspaceEditor>,
}

impl WorkspacePorts {
    /// Both ports from one adapter.
    pub fn of<T: WorkspaceSource + WorkspaceEditor + 'static>(adapter: T) -> Self {
        let adapter = Arc::new(adapter);
        Self { source: Arc::clone(&adapter) as Arc<dyn WorkspaceSource>, editor: adapter }
    }
}
