//! Worktrees, rewind and fork in the live adapter.
//!
//! Worktrees are real: a new session in a git folder gets its own on its first send
//! (`git worktree add -b jev/<title>` under the state folder), the Branch block reads git in
//! the background, and the merge sheet's choices run `git merge` and `git apply` through the
//! changes crate's adapter. Rewind, undo and fork are **refused** with a clear message: they
//! need the session's files kept as a checkpoint at the start of each turn, and the chat
//! service does not record those yet (what backs `/undo` and `/rewind` in the terminal is
//! the engine's own turn record, which the service does not expose).

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use changes::application::ports::ReadBranch;
use changes::application::worktree_view::{facts, Facts};
use changes::application::worktrees::{Merged, WorktreeError, Worktrees};
use changes::domain::worktree::{branch_name, worktree_path, Choosing, MenuAction, Merge, MergeChoice, Phase, Where, PREFIX};
use changes::infrastructure::git_cli::GitCli;
use changes::infrastructure::git_worktrees::GitWorktrees;
use jev_chat_io::service::ChatServiceHandle;
use jev_usage_core::ipc::CommandError;
use tokio::sync::watch;

use super::map::Snapshot;
use crate::application::worktree::{Done, Notes, Rewind, WorktreeActions, WorktreeHome};
use crate::domain::rewind::{Plan, RewindError, Rewound, Undone};
use crate::domain::transcript::SessionId;

/// How often the Branch block's facts are read again.
const EVERY: Duration = Duration::from_secs(2);

/// Where session worktrees live: `<state folder>/worktrees`.
pub fn root() -> PathBuf {
    jev_usage_io::engine_bridge::state_dir().map_or_else(|| PathBuf::from("worktrees"), |dir| dir.join("worktrees"))
}

/// `path` with the home folder written as `~`.
fn shown(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

/// The worktree of the live chat: what the block shows, and what its buttons do.
pub struct LiveWorktree {
    service: ChatServiceHandle,
    runtime: tokio::runtime::Handle,
    seen: Rc<RefCell<watch::Receiver<Arc<Snapshot>>>>,
    facts: Arc<Mutex<(Option<Facts>, Instant)>>,
    /// Asks the reader for a fresh read: it sleeps without one while the app is hidden.
    wake: Arc<tokio::sync::Notify>,
    root: PathBuf,
    choice: Cell<Where>,
    bring: Cell<bool>,
}

impl LiveWorktree {
    /// The worktree port over `service`; reads git in the background every two seconds while a
    /// window is shown, and not at all while the app is hidden (the next look asks for a read).
    pub fn start(service: ChatServiceHandle, runtime: &tokio::runtime::Handle, seen: Rc<RefCell<watch::Receiver<Arc<Snapshot>>>>, home: Option<PathBuf>) -> Rc<Self> {
        let root = root();
        let slot = Arc::new(Mutex::new((None, Instant::now())));
        let wake = Arc::new(tokio::sync::Notify::new());
        let (reading, into, under, woken) = (service.clone(), Arc::clone(&slot), root.clone(), Arc::clone(&wake));
        runtime.spawn(async move {
            loop {
                let (folder, _) = reading.workspace_scope();
                let (home, under) = (home.clone(), under.clone());
                let read = tokio::task::spawn_blocking(move || {
                    let text = shown(&folder, home.as_deref());
                    facts(&GitCli as &dyn ReadBranch, &GitWorktrees, &folder, &under, &text)
                })
                .await
                .ok()
                .flatten();
                *into.lock().unwrap_or_else(PoisonError::into_inner) = (read, Instant::now());
                if waffle::presence::is_hidden() {
                    woken.notified().await;
                } else {
                    tokio::select! {
                        () = tokio::time::sleep(EVERY) => {}
                        () = woken.notified() => {}
                    }
                }
            }
        });
        Rc::new(Self { service, runtime: runtime.clone(), seen, facts: slot, wake, root, choice: Cell::new(Where::Worktree), bring: Cell::new(false) })
    }

    fn facts(&self) -> Option<Facts> {
        let (facts, read) = self.facts.lock().unwrap_or_else(PoisonError::into_inner).clone();
        // Read longer ago than the reader's step: it slept while the app was hidden.
        if read.elapsed() > EVERY * 2 {
            self.wake.notify_one();
        }
        facts
    }

    fn folder(&self) -> PathBuf {
        PathBuf::from(&*self.seen.borrow().borrow().folder)
    }

    fn is_new(&self) -> bool {
        self.seen.borrow().borrow().transcript.turns().is_empty()
    }

    /// What the first send of a new session in a git folder has to do first, decided on the UI
    /// thread: make the worktree and move the service into it. `None` when the session works
    /// in your folder (chosen, not a git folder, or it already has turns).
    pub fn before_send(&self, text: &str) -> Option<Start> {
        let facts = self.facts()?;
        let in_folder = matches!(facts.view.phase, Phase::Folder { .. });
        (self.is_new() && in_folder && self.choice.get() == Where::Worktree).then(|| Start { repo: self.folder(), text: text.to_owned(), bring: self.bring.get() && facts.uncommitted > 0, root: self.root.clone() })
    }
}

/// The first send's worktree, ready to make.
pub struct Start {
    repo: PathBuf,
    text: String,
    bring: bool,
    root: PathBuf,
}

impl Start {
    /// Makes the worktree, off the async threads, and moves the service into it.
    pub async fn run(self, service: &ChatServiceHandle) -> Result<(), CommandError> {
        let made = tokio::task::spawn_blocking(move || {
            let top = changes::infrastructure::git_worktrees::top_of(&self.repo).ok_or(CommandError::Io)?;
            let branch = branch_name(PREFIX, &self.text, |name| GitWorktrees.branch_exists(&top, name));
            let path = worktree_path(&self.root, &top, &branch);
            GitWorktrees.create(&top, &branch, &path, self.bring).map(|made| made.path).map_err(|_| CommandError::Io)
        })
        .await
        .map_err(|_| CommandError::Io)??;
        service.set_workspace(made.to_string_lossy().into_owned()).await.map(|_| ())
    }
}

impl WorktreeHome for LiveWorktree {
    fn view(&self) -> Option<changes::domain::worktree::WorktreeView> {
        self.facts().map(|facts| facts.view)
    }

    fn choosing(&self) -> Option<Choosing> {
        let facts = self.facts()?;
        let Phase::Folder { .. } = facts.view.phase else { return None };
        self.is_new().then(|| Choosing { choice: self.choice.get(), base: facts.view.base.clone(), bring: (facts.uncommitted > 0).then(|| (facts.uncommitted, self.bring.get())) })
    }

    fn choose(&self, choice: Where) {
        self.choice.set(choice);
    }

    fn toggle_bring(&self) {
        self.bring.set(!self.bring.get());
    }

    fn merge_sheet(&self) -> Option<Merge> {
        let facts = self.facts()?;
        let behind = match &facts.view.phase {
            Phase::Behind { moved, file, .. } => Some(changes::domain::worktree::Behind { moved: *moved, file: file.clone() }),
            Phase::Working { .. } => None,
            _ => return None,
        };
        let main = changes::infrastructure::git_worktrees::main_of(&self.folder())?;
        Some(Merge {
            branch: facts.view.branch.clone(),
            base: facts.view.base.clone(),
            folder: shown(&main, std::env::var_os("HOME").map(PathBuf::from).as_deref()),
            commits: facts.commits,
            uncommitted: facts.uncommitted,
            behind,
            folder_clear: true,
            remove_after: true,
            choice: MergeChoice::Merge,
        })
    }

    fn path(&self) -> Option<PathBuf> {
        Some(self.folder())
    }

    /// Renaming a branch and a terminal in the worktree are not offered yet.
    fn supports(&self, action: MenuAction) -> bool {
        !matches!(action, MenuAction::RenameBranch | MenuAction::OpenInTerminal)
    }
}

impl WorktreeActions for LiveWorktree {
    fn merge(&self, choice: MergeChoice, remove: bool) -> Done<Merged, WorktreeError> {
        let (folder, service) = (self.folder(), self.service.clone());
        let ran = self.runtime.spawn(async move {
            let main = changes::infrastructure::git_worktrees::main_of(&folder);
            let merged = tokio::task::spawn_blocking(move || GitWorktrees.merge(&folder, choice, remove)).await.map_err(|_| WorktreeError::Failed("The merge stopped unexpectedly. Nothing was changed.".to_owned()))??;
            // The worktree is gone: the session carries on in your folder.
            if let (Merged::Landed { removed: true }, Some(main)) = (&merged, main) {
                let _ = service.set_workspace(main.to_string_lossy().into_owned()).await;
            }
            Ok(merged)
        });
        Box::pin(async move { ran.await.unwrap_or_else(|_| Err(WorktreeError::Failed("The merge stopped unexpectedly. Nothing was changed.".to_owned()))) })
    }

    fn remove(&self) -> Done<(), WorktreeError> {
        let (folder, service) = (self.folder(), self.service.clone());
        let ran = self.runtime.spawn(async move {
            let main = changes::infrastructure::git_worktrees::main_of(&folder);
            let at = folder.clone();
            tokio::task::spawn_blocking(move || GitWorktrees.remove(&at)).await.map_err(|_| WorktreeError::Failed("The removal stopped unexpectedly.".to_owned()))??;
            if let Some(main) = main {
                let _ = service.set_workspace(main.to_string_lossy().into_owned()).await;
            }
            Ok(())
        });
        Box::pin(async move { ran.await.unwrap_or_else(|_| Err(WorktreeError::Failed("The removal stopped unexpectedly.".to_owned()))) })
    }

    fn recreate(&self) -> Done<(), WorktreeError> {
        Box::pin(std::future::ready(Err(WorktreeError::Failed("Recreating a worktree is not available yet. The branch and its commits are safe.".to_owned()))))
    }
}

/// Rewind, undo and fork, refused: see the module's note.
pub struct RefusedRewind;

const WHY: &str = "Rewind needs each turn's files kept as a checkpoint, and the chat service does not record them yet. Nothing was changed.";

fn refused<T: Send + 'static>() -> Done<T, RewindError> {
    Box::pin(std::future::ready(Err(RewindError::NoCheckpoints(WHY.to_owned()))))
}

impl Rewind for RefusedRewind {
    fn plan(&self, _: usize) -> Result<Plan, RewindError> {
        Err(RewindError::NoCheckpoints(WHY.to_owned()))
    }

    fn rewind(&self, _: usize) -> Done<Rewound, RewindError> {
        refused()
    }

    fn restore(&self) -> Done<(), RewindError> {
        refused()
    }

    fn fork(&self, _: Option<usize>) -> Done<SessionId, RewindError> {
        Box::pin(std::future::ready(Err(RewindError::NoCheckpoints("Fork needs the files as they were before the turn, and the chat service does not record them yet. Nothing was changed.".to_owned()))))
    }

    fn undo(&self) -> Done<Undone, RewindError> {
        Box::pin(std::future::ready(Err(RewindError::NoCheckpoints("Undo needs the files as they were before the turn, and the chat service does not record them yet. Nothing was changed.".to_owned()))))
    }

    fn redo(&self) -> Done<(), RewindError> {
        refused()
    }

    fn notes(&self) -> Notes {
        Notes::default()
    }
}
