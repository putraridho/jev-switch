//! The Branch block's publishing: what GitHub says about the branch, the commit card and the
//! Create PR card that take the composer's place, "Fix failing check", and the confirm before a
//! merge. Git and GitHub are asked in the background and only when a button is pressed (reading
//! the pull request needs no press); nothing here pushes or merges by itself.

use std::rc::Rc;
use std::time::Duration;

use gpui::{prelude::*, AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Window};
use waffle::field::area::TextArea;
use waffle::field::FieldEvent;
use waffle::Waffle;

use super::block::{branch_block, OnOpen};
use super::pullline::{Act, OnAct, PrView};
use super::watch::{BranchWatch, Changed};
use crate::application::ports::{ChangesPorts, GitError};
use crate::application::publish::{Opened, PublishPorts};
use crate::domain::branch::{BlockState, Branch};
use crate::domain::pull::{self, CommitFile, Fix, PrDraft, Standing};
use crate::domain::scope::Scope;

/// What the block asks of the screen: things only it can do.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PublishEvent {
    /// Send this as the next message of the session ("Fix failing check").
    Send(String),
    /// Open this page in the browser.
    Open(String),
    /// Sign in to GitHub (`gh auth login`), somewhere the person can answer it.
    SignIn,
}

/// The card that takes the composer's place.
pub(super) enum Card {
    /// "Commit 2 files".
    Commit(CommitCard),
    /// "Create PR".
    Pr(PrCard),
}

/// The commit card's state.
pub(super) struct CommitCard {
    pub files: Vec<CommitFile>,
    pub text: Entity<TextArea>,
    pub caption: String,
    pub error: Option<String>,
}

/// The Create PR card's state.
pub(super) struct PrCard {
    pub draft: PrDraft,
    pub title: Entity<TextArea>,
    pub body: Entity<TextArea>,
    pub error: Option<String>,
}

/// The publishing of one session's branch.
pub struct Publishing {
    pub(super) ports: ChangesPorts,
    pub(super) publish: PublishPorts,
    pub(super) watch: Entity<BranchWatch>,
    pub(super) standing: Standing,
    pub(super) fix: Fix,
    /// The failing output "Fix failing check" sends, with the check's name.
    pub(super) output: Option<(String, String)>,
    pub(super) card: Option<Card>,
    /// The merge dialog is open.
    pub(super) confirm: bool,
    pub(super) busy: Option<&'static str>,
    pub(super) error: Option<String>,
    pub(super) focus: FocusHandle,
    pub(super) mode: Option<waffle::Mode>,
    pending: Opened,
}

impl EventEmitter<PublishEvent> for Publishing {}

impl Focusable for Publishing {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// How long to wait before asking GitHub again: soon while checks run, rarely otherwise.
fn pause(standing: &Standing) -> Duration {
    match standing {
        Standing::Ready(Some(pull)) if pull.count(pull::CheckState::Running) > 0 => Duration::from_secs(30),
        _ => Duration::from_secs(120),
    }
}

impl Publishing {
    /// Publishing over `ports`' folder with `publish`; `watch` is the branch it refreshes after a
    /// commit or a push.
    pub fn new(ports: ChangesPorts, publish: PublishPorts, watch: Entity<BranchWatch>, mode: Option<waffle::Mode>, cx: &mut Context<Self>) -> Self {
        cx.subscribe(&watch, |this, _, _: &Changed, cx| this.refresh(cx)).detach();
        let (fix, publish_opened) = (publish.fix, publish.opened);
        let this = Self { ports, publish, watch, standing: Standing::Reading, fix, output: None, card: None, confirm: false, busy: None, error: None, focus: cx.focus_handle(), mode, pending: publish_opened };
        this.start(cx);
        this
    }

    /// Opens what the ports say is open from the start (a design frame), once there is a window.
    pub fn begin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match std::mem::take(&mut self.pending) {
            Opened::Nothing => {}
            Opened::Commit => self.open_commit(window, cx),
            Opened::Pr => self.open_pr(window, cx),
            Opened::Merge => {
                self.confirm = true;
                cx.notify();
            }
        }
    }

    /// Whether something is waiting for [`Publishing::begin`].
    pub fn wants_begin(&self) -> bool {
        self.pending != Opened::Nothing
    }

    /// Whether a card is open in the composer's place.
    pub fn has_card(&self) -> bool {
        self.card.is_some()
    }

    /// Whether the merge confirmation dialog is open.
    pub fn has_confirm(&self) -> bool {
        self.confirm
    }

    /// What GitHub said.
    pub fn standing(&self) -> &Standing {
        &self.standing
    }

    fn branch(&self, cx: &App) -> Option<Branch> {
        match self.watch.read(cx).state() {
            BlockState::Branch(branch) => Some(branch.clone()),
            _ => None,
        }
    }

    /// Asks GitHub about the branch now, off the UI thread.
    pub fn refresh(&self, cx: &mut Context<Self>) {
        let Some(branch) = self.branch(cx) else { return };
        let (hub, folder) = (std::sync::Arc::clone(&self.publish.hub), self.ports.folder.clone());
        let read = cx.background_spawn(async move { hub.standing(&folder, &branch.name) });
        cx.spawn(async move |this, cx| {
            let standing = read.await;
            let _ = this.update(cx, |this, cx| this.set_standing(standing, cx));
        })
        .detach();
    }

    fn start(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            // The branch is read first; the first answer waits for it.
            cx.background_executor().timer(Duration::from_millis(50)).await;
            loop {
                let Ok(wait) = this.update(cx, |this, cx| {
                    this.refresh(cx);
                    pause(&this.standing)
                }) else {
                    return;
                };
                cx.background_executor().timer(wait).await;
            }
        })
        .detach();
    }

    fn set_standing(&mut self, standing: Standing, cx: &mut Context<Self>) {
        if self.standing == standing {
            return;
        }
        self.standing = standing;
        let mut start_fix = false;
        let mut read: Option<crate::domain::pull::Check> = None;
        if let Standing::Ready(Some(pull)) = &self.standing {
            self.fix.settled(pull);
            start_fix = self.fix.due(pull);
            read = pull.first_failed().filter(|check| self.output.as_ref().is_none_or(|(name, _)| *name != check.name)).cloned();
        } else {
            self.fix = Fix { active: false, tries: 0, ..self.fix };
        }
        if let Some(check) = read {
            self.read_output(check, start_fix, cx);
        } else if start_fix {
            self.send_fix(cx);
        }
        cx.notify();
    }

    /// Reads the failing output of `check` off the UI thread, then keeps it (and sends it when
    /// `then_send`).
    fn read_output(&mut self, check: crate::domain::pull::Check, then_send: bool, cx: &mut Context<Self>) {
        let (hub, folder) = (std::sync::Arc::clone(&self.publish.hub), self.ports.folder.clone());
        let name = check.name.clone();
        let read = cx.background_spawn(async move { hub.failing_output(&folder, &check) });
        cx.spawn(async move |this, cx| {
            let result = read.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(text) => {
                        this.output = Some((name, text));
                        if then_send {
                            this.send_fix(cx);
                        }
                    }
                    Err(why) => this.error = Some(why.0),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// "Fix failing check": the failing output goes to the session's next turn.
    fn fix_now(&mut self, cx: &mut Context<Self>) {
        let Standing::Ready(Some(pull)) = &self.standing else { return };
        let Some(check) = pull.first_failed().cloned() else { return };
        if self.output.as_ref().is_some_and(|(name, _)| *name == check.name) {
            self.send_fix(cx);
        } else {
            self.read_output(check, true, cx);
        }
    }

    fn send_fix(&mut self, cx: &mut Context<Self>) {
        let Standing::Ready(Some(pull)) = &self.standing else { return };
        let (Some(check), Some((_, output))) = (pull.first_failed(), self.output.as_ref()) else { return };
        let message = pull::fix_message(check, output);
        self.fix.begin();
        self.error = None;
        cx.emit(PublishEvent::Send(message));
        cx.notify();
    }

    /// What a press in the block asks for.
    pub fn act(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        match act {
            Act::Commit => self.open_commit(window, cx),
            Act::Push => self.push(cx),
            Act::CreatePr => self.open_pr(window, cx),
            Act::Merge => {
                self.confirm = true;
                cx.notify();
            }
            Act::Fix => self.fix_now(cx),
            Act::StopFix => {
                self.fix.stop();
                cx.notify();
            }
            Act::ToggleAuto => {
                self.fix.auto = !self.fix.auto;
                if matches!(&self.standing, Standing::Ready(Some(pull)) if self.fix.due(pull)) {
                    self.fix_now(cx);
                }
                cx.notify();
            }
            Act::Open(url) => cx.emit(PublishEvent::Open(url)),
            Act::SignIn => cx.emit(PublishEvent::SignIn),
        }
    }

    /// Pushes the branch; the block says "Pushing…" meanwhile.
    pub fn push(&mut self, cx: &mut Context<Self>) {
        self.work("Pushing…", |publish, folder| publish.publish.push(folder).map_err(|e| why(&e)), cx);
    }

    /// Runs `job` off the UI thread under the label `busy`, then refreshes the branch and GitHub.
    pub(super) fn work(&mut self, busy: &'static str, job: impl FnOnce(&PublishPorts, &std::path::Path) -> Result<(), String> + Send + 'static, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        self.busy = Some(busy);
        self.error = None;
        let (publish, folder) = (self.publish.clone(), self.ports.folder.clone());
        let run = cx.background_spawn(async move { job(&publish, &folder) });
        cx.spawn(async move |this, cx| {
            let result = run.await;
            let _ = this.update(cx, |this, cx| {
                this.busy = None;
                match result {
                    Ok(()) => {
                        this.card = None;
                        this.watch.update(cx, |watch, cx| watch.refresh(cx));
                        this.refresh(cx);
                    }
                    Err(why) => match &mut this.card {
                        Some(Card::Commit(card)) => card.error = Some(why),
                        Some(Card::Pr(card)) => card.error = Some(why),
                        None => this.error = Some(why),
                    },
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Opens the commit card: the files and a drafted message are read in the background.
    pub fn open_commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.card.is_some() || self.busy.is_some() {
            return;
        }
        let (publish, drafts, folder) = (std::sync::Arc::clone(&self.publish.publish), std::sync::Arc::clone(&self.publish.drafts), self.ports.folder.clone());
        let read = cx.background_spawn(async move {
            let files = publish.files(&folder)?;
            let draft = drafts.commit(&folder, &files);
            Ok::<_, GitError>((files, draft))
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = read.await;
            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok((files, draft)) => {
                    let text = cx.new(|cx| TextArea::new("Describe the change", None, cx));
                    text.update(cx, |area, cx| area.set_text(&draft.text(), window, cx));
                    cx.subscribe_in(&text, window, |this, area, event: &FieldEvent, window, cx| match event {
                        // Enter writes a new line here: the message has a body.
                        FieldEvent::Submit => area.update(cx, |area, cx| area.insert("\n", window, cx)),
                        FieldEvent::Escape => this.cancel(cx),
                        FieldEvent::Changed => cx.notify(),
                    })
                    .detach();
                    window.focus(&text.focus_handle(cx), cx);
                    this.card = Some(Card::Commit(CommitCard { files, text, caption: draft.caption(), error: None }));
                    cx.notify();
                }
                Err(error) => {
                    this.error = Some(why(&error));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Opens the Create PR card, drafted from the branch's commits.
    pub fn open_pr(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.card.is_some() || self.busy.is_some() {
            return;
        }
        let (git, drafts, folder) = (std::sync::Arc::clone(&self.ports.git), std::sync::Arc::clone(&self.publish.drafts), self.ports.folder.clone());
        let read = cx.background_spawn(async move {
            let history = git.history(&folder)?;
            let files = git.changes(&folder, &Scope::Everything).map(|set| set.len()).unwrap_or(0);
            Ok::<_, GitError>(drafts.pull_request(&history, files))
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = read.await;
            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok(draft) => {
                    let (title, body) = (cx.new(|cx| TextArea::new("Title", None, cx)), cx.new(|cx| TextArea::new("What it changes", None, cx)));
                    title.update(cx, |area, cx| area.set_text(&draft.title, window, cx));
                    body.update(cx, |area, cx| area.set_text(&draft.body, window, cx));
                    let next = body.clone();
                    cx.subscribe_in(&title, window, move |this, _, event: &FieldEvent, window, cx| match event {
                        FieldEvent::Submit => window.focus(&next.focus_handle(cx), cx),
                        FieldEvent::Escape => this.cancel(cx),
                        FieldEvent::Changed => cx.notify(),
                    })
                    .detach();
                    cx.subscribe_in(&body, window, |this, area, event: &FieldEvent, window, cx| match event {
                        FieldEvent::Submit => area.update(cx, |area, cx| area.insert("\n", window, cx)),
                        FieldEvent::Escape => this.cancel(cx),
                        FieldEvent::Changed => cx.notify(),
                    })
                    .detach();
                    window.focus(&title.focus_handle(cx), cx);
                    this.card = Some(Card::Pr(PrCard { draft, title, body, error: None }));
                    cx.notify();
                }
                Err(error) => {
                    this.error = Some(why(&error));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Closes the card; nothing is committed or created.
    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        if self.confirm {
            self.confirm = false;
        } else {
            self.card = None;
        }
        cx.notify();
    }

    /// Commits the ticked files with the message in the box; `push` pushes after.
    pub fn commit(&mut self, push: bool, cx: &mut Context<Self>) {
        let Some(Card::Commit(card)) = &mut self.card else { return };
        let message = card.text.read(cx).text().trim().to_owned();
        let paths: Vec<String> = card.files.iter().filter(|file| file.ticked).map(|file| file.path.clone()).collect();
        if message.is_empty() {
            card.error = Some("The commit message is empty.".to_owned());
            cx.notify();
            return;
        }
        if paths.is_empty() {
            card.error = Some("Tick a file to commit.".to_owned());
            cx.notify();
            return;
        }
        self.work(if push { "Committing and pushing…" } else { "Committing…" }, move |ports, folder| {
            ports.publish.commit(folder, &message, &paths).map_err(|e| why(&e))?;
            if push {
                ports.publish.push(folder).map_err(|e| why(&e))?;
            }
            Ok(())
        }, cx);
    }

    /// Creates the pull request from the card; a draft when `as_draft`.
    pub fn create_pr(&mut self, as_draft: bool, cx: &mut Context<Self>) {
        let Some(Card::Pr(card)) = &self.card else { return };
        let mut draft = card.draft.clone();
        draft.title = card.title.read(cx).text().trim().to_owned();
        draft.body = card.body.read(cx).text().trim().to_owned();
        if draft.title.is_empty() {
            if let Some(Card::Pr(card)) = &mut self.card {
                card.error = Some("The title is empty.".to_owned());
            }
            cx.notify();
            return;
        }
        self.work("Creating…", move |ports, folder| {
            // A pull request needs the branch on the remote.
            ports.publish.push(folder).map_err(|e| why(&e))?;
            ports.hub.create(folder, &draft, as_draft).map(|_| ()).map_err(|e| e.0)
        }, cx);
    }

    /// Merges the pull request after the dialog said yes.
    pub fn merge(&mut self, cx: &mut Context<Self>) {
        self.confirm = false;
        let Standing::Ready(Some(pull)) = &self.standing else { return };
        let number = pull.request.number;
        self.work("Merging…", move |ports, folder| ports.hub.merge(folder, number).map_err(|e| e.0), cx);
    }

    /// The ticked files of the commit card, flipped at `index`.
    pub fn tick(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(Card::Commit(card)) = &mut self.card {
            if let Some(file) = card.files.get_mut(index) {
                file.ticked = !file.ticked;
                cx.notify();
            }
        }
    }

    /// The Branch block of the rail: the branch's block with what publishing adds.
    pub fn rail_block(this: &Entity<Self>, state: &BlockState, open: OnOpen, t: &Waffle, cx: &App) -> Option<AnyElement> {
        let me = this.read(cx);
        let weak = this.downgrade();
        let on: OnAct = Rc::new(move |act, window, cx| {
            let _ = weak.update(cx, |publishing, cx| publishing.act(act, window, cx));
        });
        let view = PrView { standing: &me.standing, fix: me.fix, busy: me.busy, error: me.error.as_deref(), output: me.output.as_ref().map(|(_, text)| text.len()) };
        branch_block(state, open, Some((view, on)), t)
    }

    /// Only the publishing rows (Commit…, Push, Create PR…, PR checks, Merge…), for a Branch
    /// block drawn by `worktree_block_with_publish`.
    pub fn section(this: &Entity<Self>, state: &BlockState, t: &Waffle, cx: &App) -> Vec<AnyElement> {
        let BlockState::Branch(branch) = state else { return Vec::new() };
        let me = this.read(cx);
        let weak = this.downgrade();
        let on: OnAct = Rc::new(move |act, window, cx| {
            let _ = weak.update(cx, |publishing, cx| publishing.act(act, window, cx));
        });
        let view = PrView { standing: &me.standing, fix: me.fix, busy: me.busy, error: me.error.as_deref(), output: me.output.as_ref().map(|(_, text)| text.len()) };
        super::pullline::section(branch, &view, &on, t)
    }
}

/// Git's refusal, in words.
fn why(error: &GitError) -> String {
    match error {
        GitError::NotARepository => "This folder has no repository.".to_owned(),
        GitError::Missing => "Git is not installed.".to_owned(),
        GitError::Failed(why) => why.clone(),
    }
}
