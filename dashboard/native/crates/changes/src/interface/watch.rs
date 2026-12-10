//! The Branch block's state, kept current: git is read in the background when the view is
//! made, when asked, and when the repository's index or head moved (polled cheaply, less and
//! less often while nothing happens).

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gpui::{prelude::*, App, AsyncApp, Context, EventEmitter, Global};

use crate::application::ports::{ChangesPorts, ReadBranch};
use crate::application::review;
use crate::application::watch::{delay, full_read_due};
use crate::domain::branch::BlockState;

/// Tells that the state changed.
pub struct Changed;

/// The state of one session's branch.
pub struct BranchWatch {
    ports: ChangesPorts,
    shown: String,
    state: BlockState,
}

impl EventEmitter<Changed> for BranchWatch {}

impl BranchWatch {
    /// Reads `ports`' folder now and keeps watching it; `shown` is the folder as the rail
    /// writes it ("~/notes").
    pub fn new(ports: ChangesPorts, shown: String, cx: &mut Context<Self>) -> Self {
        let watch = Self { ports, shown, state: BlockState::Reading };
        watch.start(cx);
        watch
    }

    /// What the block shows.
    pub fn state(&self) -> &BlockState {
        &self.state
    }

    /// Reads git again now (a turn ended, or the sheet opened).
    pub fn refresh(&self, cx: &mut Context<Self>) {
        let read = self.read(cx);
        cx.spawn(async move |this, cx| {
            let state = read.await;
            let _ = this.update(cx, |watch, cx| watch.set(state, cx));
        })
        .detach();
    }

    fn set(&mut self, state: BlockState, cx: &mut Context<Self>) {
        if self.state != state {
            self.state = state;
            cx.emit(Changed);
            cx.notify();
        }
    }

    fn read(&self, cx: &mut Context<Self>) -> gpui::Task<BlockState> {
        let (git, folder, shown) = (Arc::clone(&self.ports.git), self.ports.folder.clone(), self.shown.clone());
        cx.background_spawn(async move { review::block(&*git, &folder, &shown) })
    }

    fn start(&self, cx: &mut Context<Self>) {
        let (git, folder) = (Arc::clone(&self.ports.git), self.ports.folder.clone());
        let first = self.read(cx);
        cx.spawn(async move |this, cx| {
            let state = first.await;
            if this.update(cx, |watch, cx| watch.set(state, cx)).is_err() {
                return;
            }
            let mut pulse = Pulse::new(git, folder, cx).await;
            loop {
                pulse.next(cx).await;
                let Ok(read) = this.update(cx, |watch, cx| watch.read(cx)) else { return };
                let state = read.await;
                if this.update(cx, |watch, cx| watch.set(state, cx)).is_err() {
                    return;
                }
            }
        })
        .detach();
    }
}

/// Whether a view of the branch (the rail's block, the peek's link, the sheet) is on screen.
/// The shell sets it as pages change; with none set, views count as seen.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Visible(pub bool);

impl Global for Visible {}

/// Tells the watches whether any view of the branch is on screen, so none polls for nobody.
pub fn set_visible(cx: &mut App, visible: bool) {
    if cx.try_global::<Visible>().copied() != Some(Visible(visible)) {
        cx.set_global(Visible(visible));
    }
}

/// Is somebody looking: the app has a window and a view of the branch is on it.
fn looked_at(cx: &AsyncApp) -> bool {
    cx.update(|app| !app.windows().is_empty() && app.try_global::<Visible>().is_none_or(|visible| visible.0))
}

/// How long to wait before looking again while nobody is looking.
const HIDDEN_WAIT: Duration = Duration::from_secs(2);

/// Says when git is worth reading again: cheap polls of the repository's signature, less and
/// less often while nothing moves, and none while nobody is looking.
pub struct Pulse {
    git: Arc<dyn ReadBranch>,
    folder: PathBuf,
    seen: u64,
    quiet: u32,
    missed: bool,
}

impl Pulse {
    /// A pulse over `folder`, starting from the signature it has now.
    pub async fn new(git: Arc<dyn ReadBranch>, folder: PathBuf, cx: &AsyncApp) -> Self {
        let seen = {
            let (git, folder) = (Arc::clone(&git), folder.clone());
            cx.background_executor().spawn(async move { git.signature(&folder) }).await
        };
        Self { git, folder, seen, quiet: 0, missed: false }
    }

    /// Waits until git should be read again: the repository moved, a full read is due, or the
    /// view came back after a time nobody looked.
    pub async fn next(&mut self, cx: &AsyncApp) {
        loop {
            if !looked_at(cx) {
                self.missed = true;
                self.quiet = 0;
                // With no window at all there is nothing to wait for but one opening.
                waffle::presence::until_shown(cx).await;
                cx.background_executor().timer(HIDDEN_WAIT).await;
                continue;
            }
            if self.missed {
                self.missed = false;
                self.seen = self.signature(cx).await;
                return;
            }
            cx.background_executor().timer(delay(self.quiet)).await;
            if !looked_at(cx) {
                continue;
            }
            let now = self.signature(cx).await;
            let moved = now != self.seen;
            if !moved && !full_read_due(self.quiet) {
                self.quiet = self.quiet.saturating_add(1);
                continue;
            }
            self.seen = now;
            self.quiet = if moved { 0 } else { self.quiet.saturating_add(1) };
            return;
        }
    }

    async fn signature(&self, cx: &AsyncApp) -> u64 {
        let (git, folder) = (Arc::clone(&self.git), self.folder.clone());
        cx.background_executor().spawn(async move { git.signature(&folder) }).await
    }
}
