//! Worktrees in the live adapter: a new session in a git folder gets its own on its first
//! send (`git worktree add -b jev/<title>` under the state folder), the Branch block reads git
//! in the background, and the merge sheet's choices run `git merge` and `git apply` through
//! the changes crate's adapter. Rewind, undo and fork are in `rewind.rs`.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use changes::application::ports::ReadBranch;
use changes::application::repos::{create_all, merge_all, row, row_of, shared_branch, MergedAll};
use changes::application::worktree_view::{facts, Facts};
use changes::application::worktrees::{Merged, WorktreeError, Worktrees};
use changes::domain::remote::with_body;
use changes::domain::repos::{linked_body, repo_name, MultiChoosing, MultiMerge, MultiView, RepoRow, RowPhase};
use changes::domain::worktree::{worktree_path, Choosing, MenuAction, Merge, MergeChoice, Phase, Where};
use changes::infrastructure::git_cli::GitCli;
use changes::infrastructure::git_worktrees::GitWorktrees;
use jev_chat_io::service::ChatServiceHandle;
use jev_usage_core::ipc::CommandError;
use tokio::sync::watch;

use super::map::Snapshot;
use crate::application::repos::Repositories;
use crate::application::worktree::{Done, WorktreeActions, WorktreeHome};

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

/// The name a session folder's repository goes by: a worktree at `<root>/<repo>/<slug>` takes
/// its parent's, any other folder its own.
fn name_of(folder: &Path, root: &Path) -> String {
    match folder.parent() {
        Some(parent) if folder.starts_with(root) => repo_name(parent),
        _ => repo_name(folder),
    }
}

/// The rows of the session's other folders, read off the UI thread.
fn read_others(folders: &[PathBuf], root: &Path) -> Vec<RepoRow> {
    folders
        .iter()
        .map(|folder| {
            let name = name_of(folder, root);
            let repo = folder.parent().filter(|_| folder.starts_with(root)).map_or_else(|| folder.clone(), |parent| parent.to_path_buf());
            // The row is named after `repo`; git can't say → the folder is still listed.
            row(&GitCli as &dyn ReadBranch, &GitWorktrees, &repo, folder, root, folder.is_dir()).map(|mut row| {
                row.name.clone_from(&name);
                row
            }).unwrap_or(RepoRow { name, phase: RowPhase::InPlace { uncommitted: 0 }, added: 0, removed: 0 })
        })
        .collect()
}

/// The folder a new session starts in when the open one works in `folder`: a session's own
/// worktree (under `root`) gives its repository's main folder, found by `main_of`, so the new
/// session gets a worktree of its own on its first send instead of carrying on in the last
/// one's branch. `None` keeps `folder`.
pub fn fresh_folder(folder: &Path, root: &Path, main_of: impl FnOnce(&Path) -> Option<PathBuf>) -> Option<PathBuf> {
    folder.starts_with(root).then(|| main_of(folder)).flatten().filter(|main| !main.starts_with(root))
}

/// What the background reader last read: the folder it read, its facts, the other folders'
/// rows, the cached merge readiness (off the UI thread), and when.
struct Read {
    folder: PathBuf,
    facts: Option<Facts>,
    others: Vec<RepoRow>,
    main: Option<PathBuf>,
    ready: Option<changes::domain::worktree::FolderCheck>,
    at: Instant,
}

/// Pending folders added to a new session before its first send, scoped to the session and
/// working folder they were added for so switching sessions never leaks them.
struct Pending {
    session: crate::domain::transcript::SessionId,
    folder: PathBuf,
    folders: Vec<PathBuf>,
}

/// The worktree of the live chat: what the block shows, and what its buttons do.
pub struct LiveWorktree {
    service: ChatServiceHandle,
    runtime: tokio::runtime::Handle,
    seen: Rc<RefCell<watch::Receiver<Arc<Snapshot>>>>,
    facts: Arc<Mutex<Read>>,
    /// Folders added to a new session before its first send.
    pending: RefCell<Option<Pending>>,
    /// Asks the reader for a fresh read: it sleeps without one while the app is hidden.
    wake: Arc<tokio::sync::Notify>,
    /// Incremented whenever the background reader observes a change in facts, others, or merge readiness.
    changed: watch::Sender<u64>,
    root: PathBuf,
    choice: Cell<Where>,
    bring: Cell<bool>,
}

impl LiveWorktree {
    /// The worktree port over `service`; reads git in the background every two seconds while a
    /// window is shown, and not at all while the app is hidden (the next look asks for a read).
    pub fn start(service: ChatServiceHandle, runtime: &tokio::runtime::Handle, seen: Rc<RefCell<watch::Receiver<Arc<Snapshot>>>>, home: Option<PathBuf>) -> Rc<Self> {
        let root = root();
        let slot = Arc::new(Mutex::new(Read { folder: PathBuf::new(), facts: None, others: Vec::new(), main: None, ready: None, at: Instant::now() }));
        let wake = Arc::new(tokio::sync::Notify::new());
        let (changed, _) = watch::channel(0u64);
        let (reading, into, under, woken, notify) = (service.clone(), Arc::clone(&slot), root.clone(), Arc::clone(&wake), changed.clone());
        runtime.spawn(async move {
            loop {
                let (folder, _) = reading.workspace_scope();
                let others: Vec<PathBuf> = reading.state().other_folders.iter().map(PathBuf::from).collect();
                let (home, under) = (home.clone(), under.clone());
                let read = tokio::task::spawn_blocking(move || {
                    let text = shown(&folder, home.as_deref());
                    let facts = facts(&GitCli as &dyn ReadBranch, &GitWorktrees, &folder, &under, &text);
                    let in_worktree = facts.as_ref().is_some_and(|f| matches!(f.view.phase, Phase::Working { .. } | Phase::Behind { .. }));
                    let (main, ready) = if in_worktree {
                        (changes::infrastructure::git_worktrees::main_of(&folder), Some(GitWorktrees.folder_check(&folder)))
                    } else {
                        (None, None)
                    };
                    Read { folder, facts, others: read_others(&others, &under), main, ready, at: Instant::now() }
                })
                .await
                .unwrap_or_else(|_| Read { folder: PathBuf::new(), facts: None, others: Vec::new(), main: None, ready: None, at: Instant::now() });
                let diff = {
                    let mut guard = into.lock().unwrap_or_else(PoisonError::into_inner);
                    let diff = guard.folder != read.folder || guard.facts != read.facts || guard.others != read.others || guard.main != read.main || guard.ready != read.ready;
                    *guard = read;
                    diff
                };
                if diff {
                    notify.send_modify(|n| *n = n.wrapping_add(1));
                }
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
        Rc::new(Self { service, runtime: runtime.clone(), seen, facts: slot, pending: RefCell::new(None), wake, changed, root, choice: Cell::new(Where::Worktree), bring: Cell::new(false) })
    }

    /// The last read: the folder's facts and the other folders' rows. A read of another folder
    /// (the session moved to a new one since) is nothing: the block waits for the next read
    /// rather than show the last session's branch.
    fn read(&self) -> (Option<Facts>, Vec<RepoRow>) {
        let read = self.facts.lock().unwrap_or_else(PoisonError::into_inner);
        let current = read.folder == self.folder();
        // Read longer ago than the reader's step (it slept while the app was hidden), or of
        // another folder.
        if !current || read.at.elapsed() > EVERY * 2 {
            self.wake.notify_one();
        }
        if !current {
            return (None, Vec::new());
        }
        (read.facts.clone(), read.others.clone())
    }

    /// The facts of the session's folder now, read on the spot when the last read was of
    /// another folder: the first send must know whether it makes a worktree.
    fn facts_now(&self) -> Option<Facts> {
        if let Some(facts) = self.facts() {
            return Some(facts);
        }
        let folder = self.folder();
        let home = std::env::var_os("HOME").map(PathBuf::from);
        facts(&GitCli as &dyn ReadBranch, &GitWorktrees, &folder, &self.root, &shown(&folder, home.as_deref()))
    }

    fn facts(&self) -> Option<Facts> {
        self.read().0
    }

    /// The session's other folders, as the service keeps them.
    fn others(&self) -> Vec<PathBuf> {
        self.service.state().other_folders.iter().map(PathBuf::from).collect()
    }

    fn folder(&self) -> PathBuf {
        PathBuf::from(&*self.seen.borrow().borrow().folder)
    }

    fn session_id(&self) -> crate::domain::transcript::SessionId {
        self.seen.borrow().borrow().transcript.head().id
    }

    fn is_new(&self) -> bool {
        self.seen.borrow().borrow().transcript.turns().is_empty()
    }

    /// Current session's pending folders, clearing stale entries from another session or folder.
    fn current_pending(&self) -> Vec<PathBuf> {
        let (session, folder) = (self.session_id(), self.folder());
        let mut slot = self.pending.borrow_mut();
        match slot.as_ref() {
            Some(p) if p.session == session && p.folder == folder => p.folders.clone(),
            _ => {
                *slot = None;
                Vec::new()
            }
        }
    }

    /// Mutates the current session's pending folders, initializing or resetting if the session changed.
    fn with_pending<R>(&self, f: impl FnOnce(&mut Vec<PathBuf>) -> R) -> R {
        let (session, folder) = (self.session_id(), self.folder());
        let mut slot = self.pending.borrow_mut();
        let entry = match slot.as_mut() {
            Some(p) if p.session == session && p.folder == folder => p,
            _ => {
                *slot = Some(Pending { session, folder, folders: Vec::new() });
                slot.as_mut().expect("just set")
            }
        };
        f(&mut entry.folders)
    }

    /// What the first send of a new session in a git folder has to do first, decided on the UI
    /// thread: make the worktree and move the service into it. `None` when the session works
    /// in your folder (chosen, not a git folder, or it already has turns) and has no other
    /// repositories to bring along.
    pub fn before_send(&self, text: &str) -> Option<Start> {
        if !self.is_new() {
            return None;
        }
        let facts = self.facts_now();
        let in_folder = facts.as_ref().is_some_and(|facts| matches!(facts.view.phase, Phase::Folder { .. }));
        let worktrees = in_folder && self.choice.get() == Where::Worktree;
        let others = self.with_pending(std::mem::take);
        let bring = self.bring.get() && facts.is_some_and(|facts| facts.uncommitted > 0);
        (worktrees || !others.is_empty()).then(|| Start { repo: self.folder(), others, worktrees, text: text.to_owned(), bring, root: self.root.clone() })
    }
}

/// The first send's worktrees, ready to make.
pub struct Start {
    repo: PathBuf,
    /// The session's other folders.
    others: Vec<PathBuf>,
    /// Each git repository gets its own worktree (else the folders are edited in place).
    worktrees: bool,
    text: String,
    bring: bool,
    root: PathBuf,
}

impl Start {
    /// Makes a worktree in every git repository on one branch name, off the async threads, and
    /// moves the service into the first; the others become the session's other folders.
    pub async fn run(self, service: &ChatServiceHandle) -> Result<(), CommandError> {
        let Self { repo, others, worktrees, text, bring, root } = self;
        let (primary, others) = tokio::task::spawn_blocking(move || -> Result<(Option<PathBuf>, Vec<PathBuf>), CommandError> {
            if !worktrees {
                return Ok((None, others));
            }
            let top = changes::infrastructure::git_worktrees::top_of(&repo).ok_or(CommandError::Io)?;
            let tops: Vec<Option<PathBuf>> = others.iter().map(|folder| changes::infrastructure::git_worktrees::top_of(folder)).collect();
            let git: Vec<PathBuf> = std::iter::once(top).chain(tops.iter().flatten().cloned()).collect();
            let branch = shared_branch(&GitWorktrees, &git, &text);
            let made = create_all(&GitWorktrees, &git, &branch, &root, bring).map_err(|_| CommandError::Io)?;
            let mut paths = made.into_iter().map(|created| created.path);
            let primary = paths.next();
            // A folder that isn't git is edited in place.
            let others = others.into_iter().zip(tops).map(|(folder, top)| if top.is_some() { paths.next().unwrap_or(folder) } else { folder }).collect();
            Ok((primary, others))
        })
        .await
        .map_err(|_| CommandError::Io)??;
        if let Some(primary) = primary {
            service.set_workspace(primary.to_string_lossy().into_owned()).await?;
        }
        if !others.is_empty() {
            service.set_other_folders(others.iter().map(|folder| folder.to_string_lossy().into_owned()).collect()).await?;
        }
        Ok(())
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
        let folder = self.folder();
        let (facts, main, ready) = {
            let read = self.facts.lock().unwrap_or_else(PoisonError::into_inner);
            let current = read.folder == folder;
            if !current || read.at.elapsed() > EVERY * 2 {
                self.wake.notify_one();
            }
            if !current {
                return None;
            }
            (read.facts.clone()?, read.main.clone()?, read.ready.clone()?)
        };
        let behind = match &facts.view.phase {
            Phase::Behind { moved, file, .. } => Some(changes::domain::worktree::Behind { moved: *moved, file: file.clone() }),
            Phase::Working { .. } => None,
            _ => return None,
        };
        Some(Merge {
            branch: facts.view.branch.clone(),
            base: facts.view.base.clone(),
            folder: shown(&main, std::env::var_os("HOME").map(PathBuf::from).as_deref()),
            commits: facts.commits,
            uncommitted: facts.uncommitted,
            behind,
            ready,
            remove_after: true,
            choice: MergeChoice::Merge,
        })
    }

    fn path(&self) -> Option<PathBuf> {
        Some(self.folder())
    }

    fn gone(&self) -> Option<String> {
        let seen = self.seen.borrow();
        let snapshot = seen.borrow();
        let gone = snapshot.gone.as_deref()?;
        Some(changes::domain::worktree::removed_line(gone, &snapshot.transcript.head().folder))
    }

    /// Renaming a branch and a terminal in the worktree are not offered yet.
    fn supports(&self, action: MenuAction) -> bool {
        !matches!(action, MenuAction::RenameBranch | MenuAction::OpenInTerminal)
    }

    fn changed(&self) -> crate::application::ports::Changed {
        let mut rx = self.changed.subscribe();
        Box::pin(async move { rx.changed().await.is_ok() })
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
                let _ = service.carry_on_in(main.to_string_lossy().into_owned()).await;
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
                let _ = service.carry_on_in(main.to_string_lossy().into_owned()).await;
            }
            Ok(())
        });
        Box::pin(async move { ran.await.unwrap_or_else(|_| Err(WorktreeError::Failed("The removal stopped unexpectedly.".to_owned()))) })
    }

    fn recreate(&self) -> Done<(), WorktreeError> {
        Box::pin(std::future::ready(Err(WorktreeError::Failed("Recreating a worktree is not available yet. The branch and its commits are safe.".to_owned()))))
    }
}

const STOPPED: &str = "The change stopped unexpectedly. Nothing was changed.";

fn stopped() -> WorktreeError {
    WorktreeError::Failed(STOPPED.to_owned())
}

fn told(error: CommandError) -> WorktreeError {
    WorktreeError::Failed(match error {
        CommandError::InvalidArgument => "That folder can't be added: it isn't a folder Flashboard can read.".to_owned(),
        _ => STOPPED.to_owned(),
    })
}

impl LiveWorktree {
    /// Every session folder: the one turns start in, then the others.
    fn session_folders(&self) -> Vec<PathBuf> {
        std::iter::once(self.folder()).chain(self.others()).collect()
    }

    /// Runs `work` on the runtime and wakes the reader after it.
    fn spawned<T: Send + 'static>(&self, work: impl std::future::Future<Output = Result<T, WorktreeError>> + Send + 'static) -> Done<T, WorktreeError> {
        let (ran, wake) = (self.runtime.spawn(work), Arc::clone(&self.wake));
        Box::pin(async move {
            let done = ran.await.unwrap_or_else(|_| Err(stopped()));
            wake.notify_one();
            done
        })
    }
}

impl Repositories for LiveWorktree {
    fn view(&self) -> Option<MultiView> {
        let (facts, others) = self.read();
        if others.is_empty() {
            return None;
        }
        let facts = facts?;
        let own = !matches!(facts.view.phase, Phase::Folder { .. } | Phase::NoGit);
        let (branch, base) = (facts.view.branch.clone(), facts.view.base.clone());
        let first = row_of(name_of(&self.folder(), &self.root), facts);
        Some(MultiView { branch, base, rows: std::iter::once(first).chain(others).collect(), own })
    }

    fn choosing(&self) -> Option<MultiChoosing> {
        if !self.is_new() {
            return None;
        }
        let pending = self.current_pending();
        if pending.is_empty() {
            return None;
        }
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let facts = self.facts();
        let git = facts.as_ref().is_some_and(|facts| matches!(facts.view.phase, Phase::Folder { .. }));
        Some(MultiChoosing {
            folders: std::iter::once(self.folder()).chain(pending).map(|folder| shown(&folder, home.as_deref())).collect(),
            // Not a git folder: there are no worktrees to choose.
            choice: if git { self.choice.get() } else { Where::Folder },
            base: facts.as_ref().map_or_else(|| "main".to_owned(), |facts| facts.view.base.clone()),
            bring: facts.as_ref().filter(|facts| git && facts.uncommitted > 0).map(|facts| (facts.uncommitted, self.bring.get())),
        })
    }

    fn choose(&self, choice: Where) {
        self.choice.set(choice);
    }

    fn toggle_bring(&self) {
        self.bring.set(!self.bring.get());
    }

    fn can_add(&self) -> bool {
        true
    }

    fn add(&self, folder: PathBuf) -> Done<(), WorktreeError> {
        if self.session_folders().contains(&folder) || self.current_pending().contains(&folder) {
            return Box::pin(std::future::ready(Err(WorktreeError::Failed("That folder is already in this session.".to_owned()))));
        }
        if self.is_new() {
            self.with_pending(|pending| pending.push(folder));
            return Box::pin(std::future::ready(Ok(())));
        }
        // A session in its own worktree gives the new repository one on the same branch.
        let branch = self.facts().filter(|facts| !matches!(facts.view.phase, Phase::Folder { .. } | Phase::NoGit)).map(|facts| facts.view.branch);
        let (service, root, others) = (self.service.clone(), self.root.clone(), self.others());
        self.spawned(async move {
            let at = folder.clone();
            let made = tokio::task::spawn_blocking(move || -> Result<Option<PathBuf>, WorktreeError> {
                let (Some(branch), Some(top)) = (branch, changes::infrastructure::git_worktrees::top_of(&at)) else { return Ok(None) };
                GitWorktrees.create(&top, &branch, &worktree_path(&root, &top, &branch), false).map(|created| Some(created.path))
            });
            let made = made.await.map_err(|_| stopped())??;
            let added = made.clone().unwrap_or(folder);
            let all: Vec<String> = others.iter().chain(std::iter::once(&added)).map(|f| f.to_string_lossy().into_owned()).collect();
            if let Err(error) = service.set_other_folders(all).await {
                // The session is as it was: the worktree just made goes again.
                if let Some(made) = made {
                    let _ = tokio::task::spawn_blocking(move || GitWorktrees.remove(&made)).await;
                }
                return Err(told(error));
            }
            Ok(())
        })
    }

    fn take_out(&self, i: usize) -> Done<(), WorktreeError> {
        if self.is_new() {
            self.with_pending(|pending| {
                if i > 0 && i <= pending.len() {
                    pending.remove(i - 1);
                }
            });
            return Box::pin(std::future::ready(Ok(())));
        }
        let mut others = self.others();
        if i == 0 || i > others.len() {
            return Box::pin(std::future::ready(Ok(())));
        }
        others.remove(i - 1);
        let service = self.service.clone();
        self.spawned(async move { service.set_other_folders(others.iter().map(|f| f.to_string_lossy().into_owned()).collect()).await.map(|_| ()).map_err(told) })
    }

    fn merge_sheet(&self) -> Option<MultiMerge> {
        MultiMerge::of(&Repositories::view(self)?)
    }

    fn merge(&self, ticked: Vec<String>, choice: MergeChoice, remove: bool) -> Done<MergedAll, WorktreeError> {
        let root = self.root.clone();
        let folders = self.session_folders();
        let names: Vec<String> = folders.iter().map(|folder| name_of(folder, &root)).collect();
        let paths: Vec<PathBuf> = folders.iter().zip(&names).filter(|(folder, name)| folder.starts_with(&root) && ticked.contains(name)).map(|(folder, _)| folder.clone()).collect();
        let branch = self.facts().map(|facts| facts.view.branch).unwrap_or_default();
        let service = self.service.clone();
        self.spawned(async move {
            let (merged, mains) = tokio::task::spawn_blocking(move || {
                // Where each session folder carries on if its worktree goes.
                let mains: Vec<Option<PathBuf>> = folders.iter().map(|folder| changes::infrastructure::git_worktrees::main_of(folder)).collect();
                let mut merged = merge_all(&GitWorktrees, &paths, choice, remove);
                if let MergedAll::Each(each) = &mut merged {
                    for (name, outcome) in each.iter_mut() {
                        if let Ok(Merged::Pushed { url: Some(url) }) = outcome {
                            let others: Vec<String> = names.iter().filter(|other| *other != name).cloned().collect();
                            *url = with_body(url, &linked_body(&branch, &others));
                        }
                    }
                }
                (merged, folders.into_iter().zip(mains).collect::<Vec<_>>())
            })
            .await
            .map_err(|_| stopped())?;
            // A removed worktree's place in the session goes back to its repository's folder.
            let now: Vec<PathBuf> = mains.into_iter().map(|(folder, main)| if folder.is_dir() { folder } else { main.unwrap_or(folder) }).collect();
            if let Some((first, rest)) = now.split_first() {
                if !first.starts_with(&root) && service.workspace_scope().0 != *first {
                    let _ = service.carry_on_in(first.to_string_lossy().into_owned()).await;
                }
                let _ = service.set_other_folders(rest.iter().map(|f| f.to_string_lossy().into_owned()).collect()).await;
            }
            Ok(merged)
        })
    }

    fn folder(&self, i: usize) -> Option<PathBuf> {
        self.session_folders().get(i).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_session_from_a_worktree_starts_in_its_repository_folder() {
        let root = Path::new("/state/worktrees");
        let main = |_: &Path| Some(PathBuf::from("/home/dev/todo-api"));
        assert_eq!(fresh_folder(Path::new("/state/worktrees/todo-api/fix-tests"), root, main), Some(PathBuf::from("/home/dev/todo-api")));
        assert_eq!(fresh_folder(Path::new("/home/dev/todo-api"), root, main), None, "your own folder stays");
        assert_eq!(fresh_folder(Path::new("/state/worktrees/todo-api/gone"), root, |_: &Path| None), None, "git can't say: the folder stays");
        assert_eq!(fresh_folder(Path::new("/state/worktrees/a/b"), root, |_: &Path| Some(PathBuf::from("/state/worktrees/a/c"))), None, "never another session's worktree");
    }
}
