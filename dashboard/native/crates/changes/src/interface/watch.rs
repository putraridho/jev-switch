//! The Branch block's state, kept current: git is read in the background when the view is
//! made, when asked, and when the repository's index or head moved (polled cheaply, less and
//! less often while nothing happens).

use std::sync::Arc;

use gpui::{prelude::*, Context, EventEmitter};

use crate::application::ports::ChangesPorts;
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
            let mut quiet = 0u32;
            let mut seen = {
                let (git, folder) = (Arc::clone(&git), folder.clone());
                cx.background_executor().spawn(async move { git.signature(&folder) }).await
            };
            loop {
                cx.background_executor().timer(delay(quiet)).await;
                let now = {
                    let (git, folder) = (Arc::clone(&git), folder.clone());
                    cx.background_executor().spawn(async move { git.signature(&folder) }).await
                };
                let moved = now != seen;
                if !moved && !full_read_due(quiet) {
                    quiet = quiet.saturating_add(1);
                    continue;
                }
                seen = now;
                quiet = if moved { 0 } else { quiet.saturating_add(1) };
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
