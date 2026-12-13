//! What the Chat screen does about a session's worktree, a rewind and a fork: the Branch block
//! and its menu, the merge sheet, the rewind bar, the keys, and the marks the transcript
//! carries. The screen holds a [`State`]; the ports do the work and answer later.

use std::rc::Rc;

use changes::domain::worktree::{update_prompt, Choosing, Merge, MenuAction, Removal, NOTHING_TO_MERGE};
use changes::application::worktrees::Merged;
use changes::interface::merge_sheet::{self, merge_sheet};
use changes::interface::worktree_block::{self as block, where_block, Hints, MenuAt};
use gpui::{div, prelude::*, AnyElement, App, ClipboardItem, Context, SharedString, Window};
use waffle::{px, Waffle};

use super::ChatScreen;
use crate::application::worktree::Frame;
use crate::domain::outcomes::{Act, Banner, SessionBanner, Tone};
use crate::domain::rewind::Plan;
use crate::domain::thoughts::Unfolded;
use crate::domain::transcript::TurnId;
use crate::interface::outline::Acts;
use crate::interface::reroute::OfferAction;
use crate::interface::rewinding::{self, Keys, Marks, OnTurn, TurnAct};

/// How often an open merge sheet reads your folder again.
const MERGE_RECHECK: std::time::Duration = std::time::Duration::from_secs(2);

/// What the screen holds for worktrees, rewind and fork.
#[derive(Default)]
pub(super) struct State {
    /// The ⋯ menu, with the item the keys are on.
    pub menu: Option<usize>,
    /// Whether the current press closed the ⋯ menu, so the ⋯ itself does not open it again.
    pub menu_press: waffle::menu::OutsidePress<()>,
    /// The merge sheet, while it is open.
    pub merge: Option<Merge>,
    /// Which opening of the merge sheet the folder check follows: a later opening ends the
    /// earlier one's watch.
    pub merge_watch: u64,
    /// The merge sheet over every repository, while it is open.
    pub multi_merge: Option<changes::domain::repos::MultiMerge>,
    /// The rewind bar's turn (from 0) and what rewinding there would do.
    pub rewinding: Option<(usize, Plan)>,
    /// The turns whose reroute note is open.
    pub asides: Rc<Unfolded>,
    /// What the last action came to (what went wrong, or a merge's result), above the box until
    /// the next one.
    pub error: SessionBanner,
    /// The Remove worktree confirmation, while it is open.
    pub removing: Option<Removal>,
    /// This screen, for callbacks built where only the app is at hand.
    pub me: Option<gpui::WeakEntity<ChatScreen>>,
    /// The turn whose message shows its toolbar though nothing hovers it (a frame).
    pub tools: Option<usize>,
    /// A design frame is open: the toolbar waits for a pointer that is not there.
    pub framed: bool,
}

/// The key for `action` as a hint, else `fallback`.
fn key(cx: &App, action: &str, fallback: &'static str) -> SharedString {
    command::hint(cx, action).unwrap_or_else(|| fallback.into())
}

/// The single key of a command ("Z"): the hint's last stroke, upper case.
fn single(cx: &App, action: &str, fallback: &'static str) -> SharedString {
    command::hints(cx, action).and_then(|hints| hints.rsplit(" · ").next().map(|k| SharedString::from(k.to_uppercase()))).unwrap_or_else(|| fallback.into())
}

/// A banner, marked ✗, for what went wrong.
pub(super) fn failed(text: String) -> Banner {
    Banner { mark: "✗", tone: Tone::Fail, text, action: None }
}

/// A quiet banner, marked ✓, for what an action came to.
fn done_banner(text: String) -> Banner {
    Banner { mark: "✓", tone: Tone::Quiet, text, action: None }
}

impl ChatScreen {
    /// The keys the controls on a turn show.
    fn turn_keys(&self, cx: &App) -> Keys {
        Keys {
            rewind: single(cx, command::catalog::id::REWIND_HERE, "Z"),
            fork: single(cx, command::catalog::id::FORK_HERE, "F"),
            undo: single(cx, command::catalog::id::UNDO_EDITS, "U"),
            back: key(cx, command::catalog::id::FORK_SESSION, ""),
        }
    }

    /// What the transcript adds to its turns now.
    pub(super) fn wt_marks(&self, cx: &App) -> Marks {
        let keys = self.turn_keys(cx);
        let bar = self.wt.rewinding.as_ref();
        Marks {
            cut: bar.map(|(turn, plan)| (*turn, SharedString::from(format!("Rewind point · {}", plan.at)))),
            dim_from: bar.map(|(turn, _)| *turn),
            tools: self.wt.tools,
            hover: !self.wt.framed && self.ports.rewind.can_rewind(),
            undo: self.ports.rewind.can_undo() && self.wt.rewinding.is_none(),
            notes: self.ports.rewind.notes(),
            keys,
        }
    }

    /// What pressing a control on a turn does.
    pub(super) fn on_turn(cx: &mut Context<Self>) -> OnTurn {
        let this = cx.entity().downgrade();
        Rc::new(move |act, turn, window, cx| {
            let _ = this.update(cx, |screen, cx| screen.turn_act(act, turn, window, cx));
        })
    }

    /// What pressing a button under a turn's status line does.
    pub(super) fn on_status(cx: &mut Context<Self>) -> crate::interface::conversation::OnStatus {
        let this = cx.entity().downgrade();
        Rc::new(move |turn, act, words, _, cx| {
            let _ = this.update(cx, |screen, cx| screen.status_act(turn, act, &words, cx));
        })
    }

    /// A button under a failed or stopped turn: Retry sends its message again (on the named
    /// provider for "Retry on …"), "Continue from here" asks for the rest as a new message,
    /// "Copy details" copies the line, Undo puts the turn's edits back.
    fn status_act(&mut self, turn: TurnId, act: Act, words: &str, cx: &mut Context<Self>) {
        let ask = self.transcript.turns().iter().find(|t| t.id == turn).map(|t| t.ask.text.to_string()).unwrap_or_default();
        if let Some(text) = crate::domain::outcomes::sends(act, &ask) {
            self.publish_send = Some(text);
        }
        match act {
            Act::RetryOn(provider) => self.ports.choices.pick(crate::domain::pick::Pin::Provider(provider.as_str().into())),
            Act::CopyDetails => cx.write_to_clipboard(ClipboardItem::new_string(words.to_owned())),
            Act::UndoEdits => self.undo_edits(cx),
            Act::SetUp(_) => cx.emit(super::models::OpenSetup),
            Act::Retry | Act::Continue | Act::SendAtReset | Act::TryNow | Act::OpenUsage | Act::ChooseFolder => {}
        }
        cx.notify();
    }

    /// What pressing the way forward under a rerouted answer does.
    pub(super) fn on_offer(cx: &mut Context<Self>) -> crate::interface::reroute::OnOffer {
        let this = cx.entity().downgrade();
        Rc::new(move |act, _, cx| {
            let _ = this.update(cx, |screen, cx| screen.offer_act(act, cx));
        })
    }

    /// "Try this turn on Claude" pins the next turns to it and sends the message again; "Copy
    /// the command" copies the command to run.
    fn offer_act(&mut self, act: OfferAction, cx: &mut Context<Self>) {
        match act {
            OfferAction::Retry(provider) => {
                self.ports.choices.pick(crate::domain::pick::Pin::Provider(provider.as_str().into()));
                self.publish_send = self.transcript.turns().last().map(|turn| turn.ask.text.to_string());
            }
            OfferAction::Copy(command) => cx.write_to_clipboard(ClipboardItem::new_string(command)),
        }
        cx.notify();
    }

    /// A control in the transcript, the bar or a note was pressed.
    fn turn_act(&mut self, act: TurnAct, turn: usize, window: &mut Window, cx: &mut Context<Self>) {
        match act {
            TurnAct::Rewind => self.begin_rewind(turn, cx),
            TurnAct::Go => self.rewind_now(window, cx),
            TurnAct::Fork => self.fork_from(Some(turn), cx),
            TurnAct::Copy => {
                if let Some(turn) = self.transcript.turns().get(turn) {
                    cx.write_to_clipboard(ClipboardItem::new_string(turn.ask.text.to_string()));
                }
            }
            TurnAct::Cancel => self.end_rewind(window, cx),
            TurnAct::Restore => self.run_rewind(|ports| ports.restore(), cx),
            TurnAct::ForkRewound => {
                let done = self.ports.rewind.fork_rewound();
                self.open_fork(done, cx);
            }
            TurnAct::Undo => self.undo_edits(cx),
            TurnAct::Redo => self.run_rewind(|ports| ports.redo(), cx),
            TurnAct::Back => self.go_back(cx),
        }
    }

    /// Says `banner` above the box of the open session, or clears it with `None`.
    pub(super) fn tell(&mut self, banner: Option<Banner>, cx: &mut Context<Self>) {
        self.wt.error.set(self.transcript.head().id, banner);
        cx.notify();
    }

    /// Says why an action did nothing, quietly (no alert).
    fn say(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.tell(Some(Banner { mark: "■", tone: Tone::Quiet, text: text.into(), action: None }), cx);
    }

    /// Says what went wrong.
    pub(super) fn fail(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.tell(Some(failed(text.into())), cx);
    }

    /// Opens the rewind bar for turn `turn` (from 0): the preview of what would change.
    pub(super) fn begin_rewind(&mut self, turn: usize, cx: &mut Context<Self>) {
        match self.ports.rewind.plan(turn) {
            Ok(plan) => {
                self.wt.error.set(self.transcript.head().id, None);
                self.wt.rewinding = Some((turn, plan));
                self.scroll_to_turn = Some(turn);
                cx.notify();
            }
            Err(error) => self.fail(error.to_string(), cx),
        }
    }

    /// Closes the rewind bar; focus goes back to the box.
    fn end_rewind(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.wt.rewinding = None;
        if let Some(parts) = &self.parts {
            window.focus(&gpui::Focusable::focus_handle(&parts.composer, cx), cx);
        }
        cx.notify();
    }

    /// Brings the rewound turns back (the palette's "Restore rewound turns").
    pub(super) fn restore_turns(&mut self, cx: &mut Context<Self>) {
        if self.ports.rewind.notes().rewound.is_some() {
            self.run_rewind(|ports| ports.restore(), cx);
        }
    }

    /// Enter in the merge sheet: runs the picked way, or brings the base in when it moved.
    pub(super) fn merge_run(&mut self, cx: &mut Context<Self>) {
        if self.wt.multi_merge.is_some() {
            return self.multi_merge_act(merge_sheet::Act::Run, cx);
        }
        let behind = self.wt.merge.as_ref().is_some_and(|sheet| sheet.behind.is_some());
        self.merge_act(if behind { merge_sheet::Act::UpdateFromBase } else { merge_sheet::Act::Run }, cx);
    }

    /// F in the rewind bar: fork from the bar's turn instead.
    pub(super) fn fork_open_bar(&mut self, cx: &mut Context<Self>) {
        if let Some((turn, _)) = self.wt.rewinding {
            self.fork_from(Some(turn), cx);
        }
    }

    /// Esc in the rewind bar.
    pub(super) fn cancel_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.end_rewind(window, cx);
    }

    /// Rewinds to the turn the bar is on.
    pub(super) fn rewind_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((turn, _)) = self.wt.rewinding.take() else { return };
        // The turn's message comes back in the box, as the bar said.
        let ask = self.transcript.turns().get(turn).map(|t| t.ask.text.to_string());
        let (session, done) = (self.transcript.head().id, self.ports.rewind.rewind(turn));
        cx.spawn_in(window, async move |this, cx| {
            let result = done.await;
            let _ = this.update_in(cx, |screen, window, cx| {
                screen.wt.error.set(session, result.as_ref().err().map(|error| failed(error.to_string())));
                if let (Ok(_), Some(ask), Some(parts)) = (&result, ask, &screen.parts) {
                    let composer = parts.composer.clone();
                    if composer.read(cx).draft(cx).trim().is_empty() {
                        composer.update(cx, |composer, cx| composer.set_draft(&ask, window, cx));
                    }
                    window.focus(&gpui::Focusable::focus_handle(&composer, cx), cx);
                }
                screen.refresh(cx);
            });
        })
        .detach();
    }

    /// Runs an action of the rewind port and reads the feed again after it.
    fn run_rewind<T: 'static>(&mut self, act: impl FnOnce(&dyn crate::application::worktree::Rewind) -> crate::application::worktree::Done<T, crate::domain::rewind::RewindError>, cx: &mut Context<Self>) {
        let done = act(&*self.ports.rewind);
        self.finish(async move { done.await.map(|_| ()) }, cx);
    }

    /// Waits for `work` off the UI thread, then reads the feed again or says what failed.
    fn finish<E: std::fmt::Display + 'static>(&mut self, work: impl std::future::Future<Output = Result<(), E>> + 'static, cx: &mut Context<Self>) {
        let session = self.transcript.head().id;
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |screen, cx| {
                screen.wt.error.set(session, result.err().map(|error| failed(error.to_string())));
                screen.refresh(cx);
            });
        })
        .detach();
    }

    /// Forks a session from before turn `turn`, or after the last turn with `None`.
    pub(super) fn fork_from(&mut self, turn: Option<usize>, cx: &mut Context<Self>) {
        let done = self.ports.rewind.fork(turn);
        self.open_fork(done, cx);
    }

    /// Opens the session a fork makes once it is made, or says why it was not.
    fn open_fork(&mut self, done: crate::application::worktree::Done<crate::domain::transcript::SessionId, crate::domain::rewind::RewindError>, cx: &mut Context<Self>) {
        self.wt.rewinding = None;
        cx.spawn(async move |this, cx| {
            let result = done.await;
            let _ = this.update(cx, |screen, cx| match result {
                Ok(session) => screen.open_session(session, cx),
                Err(error) => screen.fail(error.to_string(), cx),
            });
        })
        .detach();
    }

    /// Undoes the last turn's edits.
    pub(super) fn undo_edits(&mut self, cx: &mut Context<Self>) {
        if self.ports.rewind.can_undo() {
            self.run_rewind(|ports| ports.undo(), cx);
        }
    }

    /// The fork's "Back": the session it was forked from, found by title.
    fn go_back(&mut self, cx: &mut Context<Self>) {
        let from = self.ports.rewind.notes().forked.map(|note| note.from);
        let found = from.and_then(|title| self.session_places().into_iter().find(|(_, name, _)| *name == title).map(|(id, ..)| id));
        match found {
            Some(session) => self.open_session(session, cx),
            None => self.fail("The session this one was forked from is not in the list.", cx),
        }
    }

    /// The turn Z and F act on: the outline's row when its card has the keys, else the current one.
    pub(super) fn key_turn(&self, window: &Window, cx: &App) -> usize {
        self.outline.read(cx).focused_turn(window).or_else(|| self.outline_sheet.read(cx).focused_turn(window)).unwrap_or_else(|| self.current_turn())
    }

    /// The keys the outline's rows show.
    pub(super) fn outline_acts(&self, cx: &App) -> Option<Acts> {
        let keys = self.turn_keys(cx);
        self.ports.rewind.can_rewind().then_some(Acts { rewind: keys.rewind, fork: keys.fork })
    }

    // ---------- the Branch block ----------

    /// The Branch block of a session with a worktree, or the choice a new session makes.
    pub(super) fn worktree_block(&self, t: &Waffle, cx: &App) -> Option<AnyElement> {
        let unsupported = MenuAction::ALL.into_iter().filter(|item| !self.ports.worktree.supports(*item)).collect();
        let hints = Hints {
            review: key(cx, command::catalog::id::REVIEW_CHANGES, ""),
            files: changes::domain::worktree::file_manager(command::keymap(cx).platform().is_mac(), command::keymap(cx).platform() == command::Platform::Windows),
            unsupported,
        };
        let this = self.wt.me.clone()?;
        let act: block::OnAct = Rc::new(move |act, window, cx| {
            let _ = this.update(cx, |screen, cx| screen.block_act(act, window, cx));
        });
        if let Some(view) = self.ports.worktree.view() {
            let publish = match (&self.publishing, &self.branch) {
                (Some(publishing), Some((_, watch, _))) => changes::interface::publishing::Publishing::section(publishing, watch.read(cx).state(), t, cx),
                _ => Vec::new(),
            };
            return Some(block::worktree_block_with_publish(&view, self.wt.menu.map(MenuAt), &hints, &act, publish, t));
        }
        let Choosing { choice, base, bring } = self.ports.worktree.choosing()?;
        Some(where_block(choice, bring, &base, &act, t))
    }

    /// Something in the Branch block was pressed.
    /// The ⋯ of the Branch block: opens its menu, or closes it (also when this press already
    /// closed it from outside).
    pub(super) fn toggle_menu(&mut self, cx: &mut Context<Self>) {
        let open = self.wt.menu.is_some();
        self.wt.menu = self.wt.menu_press.opens((), open).then_some(0);
        cx.notify();
    }

    /// A press outside the Branch block's ⋯ menu, or Escape: it closes. True when it was open.
    pub(super) fn close_menu(&mut self, cx: &mut Context<Self>) -> bool {
        if self.wt.menu.take().is_none() {
            return false;
        }
        self.wt.menu_press.closed(());
        cx.notify();
        true
    }

    /// Keyboard navigation while the Branch or multi-repo ⋯ menu is open: Up/Down moves the
    /// highlight, Enter activates it, Escape closes it. Returns true when the key was handled.
    pub(super) fn menu_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let Some(at) = self.wt.menu else { return false };
        if key == "escape" {
            return self.close_menu(cx);
        }
        if let Some(view) = self.ports.repos.view() {
            let items = view.menu();
            if items.is_empty() {
                return false;
            }
            match key {
                "up" => {
                    self.wt.menu = Some(if at == 0 { items.len() - 1 } else { at - 1 });
                    cx.notify();
                    return true;
                }
                "down" => {
                    self.wt.menu = Some((at + 1) % items.len());
                    cx.notify();
                    return true;
                }
                "enter" => {
                    self.wt.menu = None;
                    if let Some(&item) = items.get(at) {
                        self.repos_menu_item(item, cx);
                    }
                    cx.notify();
                    return true;
                }
                _ => return false,
            }
        }
        if let Some(view) = self.ports.worktree.view() {
            let items: Vec<MenuAction> = view.menu().into_iter().filter(|item| self.ports.worktree.supports(*item)).collect();
            if items.is_empty() {
                return false;
            }
            match key {
                "up" => {
                    self.wt.menu = Some(if at == 0 { items.len() - 1 } else { at - 1 });
                    cx.notify();
                    return true;
                }
                "down" => {
                    self.wt.menu = Some((at + 1) % items.len());
                    cx.notify();
                    return true;
                }
                "enter" => {
                    self.wt.menu = None;
                    if let Some(&item) = items.get(at) {
                        self.menu_item(item, cx);
                    }
                    cx.notify();
                    return true;
                }
                _ => return false,
            }
        }
        false
    }

    fn block_act(&mut self, act: block::Act, window: &mut Window, cx: &mut Context<Self>) {
        use block::Act;
        match act {
            Act::Review => self.open_changes(cx),
            Act::Merge => self.open_merge(window, cx),
            Act::UpdateFromBase => self.update_from_base(cx),
            Act::Recreate => self.worktree_work(|ports| ports.recreate(), cx),
            Act::Remove => self.ask_remove(cx),
            Act::ToggleMenu => self.toggle_menu(cx),
            Act::CloseMenu => {
                self.close_menu(cx);
            }
            Act::Menu(item) => {
                self.wt.menu = None;
                self.menu_item(item, cx);
            }
            Act::Choose(which) => {
                self.ports.worktree.choose(which);
                cx.notify();
            }
            Act::Bring => {
                self.ports.worktree.toggle_bring();
                cx.notify();
            }
        }
    }

    /// An item of the ⋯ menu.
    pub(super) fn menu_item(&mut self, item: MenuAction, cx: &mut Context<Self>) {
        let path = self.ports.worktree.path();
        match item {
            MenuAction::UpdateFromBase => self.update_from_base(cx),
            MenuAction::OpenInFiles => match path {
                Some(path) => cx.reveal_path(&path),
                None => self.fail("There is no worktree folder to open.", cx),
            },
            MenuAction::CopyPath => match path {
                Some(path) => cx.write_to_clipboard(ClipboardItem::new_string(path.display().to_string())),
                None => self.fail("There is no worktree folder to copy.", cx),
            },
            MenuAction::RemoveWorktree => self.ask_remove(cx),
            MenuAction::OpenInTerminal | MenuAction::RenameBranch => self.fail("This is not available for a session's worktree yet.", cx),
        }
    }

    /// "Remove worktree…": asks first, naming the branch, the sessions in it and its work.
    pub(super) fn ask_remove(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.ports.worktree.view() else { return self.fail("There is no worktree folder to remove.", cx) };
        let folder = self.ports.worktree.path().and_then(|path| path.file_name().map(|name| name.to_string_lossy().into_owned())).unwrap_or_default();
        let sessions = crate::domain::sessions::working_in(&self.ports.sessions.list(), &folder);
        match Removal::of(&view, sessions) {
            Some(removal) => {
                self.wt.menu = None;
                self.wt.removing = Some(removal);
                cx.notify();
            }
            None => self.fail("There is no worktree folder to remove.", cx),
        }
    }

    /// The confirmation's "Remove worktree": the folder goes, the branch stays.
    fn confirm_remove(&mut self, cx: &mut Context<Self>) {
        if self.wt.removing.take().is_some_and(|removal| removal.allowed()) {
            self.worktree_work(|ports| ports.remove(), cx);
        }
        cx.notify();
    }

    /// Closes the confirmation without removing anything.
    pub(super) fn cancel_remove(&mut self, cx: &mut Context<Self>) {
        if self.wt.removing.take().is_some() {
            cx.notify();
        }
    }

    /// The Remove worktree confirmation over a scrim, when it is open.
    pub(super) fn removal_overlay(&self, compact: bool, t: &Waffle, cx: &mut Context<Self>) -> Option<AnyElement> {
        use waffle::button::{button, disabled_button, Look};
        let removal = self.wt.removing.as_ref()?;
        let cancel = button("worktree-remove-cancel", "Cancel", None, Look::Default, t).on_click(cx.listener(|screen, _, _, cx| screen.cancel_remove(cx)));
        let confirm = if removal.allowed() {
            button("worktree-remove-confirm", "Remove worktree", None, Look::DangerFill, t).on_click(cx.listener(|screen, _, _, cx| screen.confirm_remove(cx))).into_any_element()
        } else {
            disabled_button("worktree-remove-confirm", None, "Remove worktree", Look::DangerFill, t).into_any_element()
        };
        let body = div().flex().flex_col().gap(px(8.0)).children(removal.lines().into_iter().map(|line| div().child(line)));
        let me = self.wt.me.clone();
        let close: waffle::dialog::OnScrim = Box::new(move |_, cx| {
            if let Some(me) = &me {
                let _ = me.update(cx, |screen, cx| screen.cancel_remove(cx));
            }
        });
        let dialog = waffle::dialog::Dialog { title: removal.title().into(), body: body.into_any_element(), actions: vec![cancel.into_any_element(), confirm] };
        Some(waffle::dialog::dialog(dialog, compact, Some(close), t).into_any_element())
    }

    /// "Update from main": a turn in the worktree that brings the base in.
    pub(super) fn update_from_base(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.ports.worktree.view() else { return };
        self.publish_send = Some(update_prompt(&view.base));
        cx.notify();
    }

    /// Runs an action of the worktree and reads the feed again after it.
    fn worktree_work(&mut self, act: impl FnOnce(&dyn crate::application::worktree::WorktreeActions) -> crate::application::worktree::Done<(), changes::application::worktrees::WorktreeError>, cx: &mut Context<Self>) {
        let done = act(&*self.ports.worktree_actions);
        self.finish(done, cx);
    }

    // ---------- the merge sheet ----------

    /// "Merge into main": the Changes sheet's M, the palette and the Branch block open the merge sheet.
    pub fn merge_into_base(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_merge(window, cx);
    }

    /// Opens the merge sheet; the keys go to it.
    pub(super) fn open_merge(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open_multi_merge() {
            window.focus(&self.focus, cx);
            cx.notify();
            return;
        }
        match self.ports.worktree.merge_sheet() {
            Some(sheet) if !sheet.has_work() => self.say(format!("{NOTHING_TO_MERGE}: {} has no commits over {} and nothing uncommitted.", sheet.branch, sheet.base), cx),
            Some(sheet) => {
                self.wt.menu = None;
                self.wt.merge = Some(sheet);
                self.watch_merge_folder(cx);
                window.focus(&self.focus, cx);
                cx.notify();
            }
            None => self.fail("There is nothing to merge: this session has no worktree.", cx),
        }
    }

    /// While the merge sheet is open, reads your folder again now and then, so what the sheet
    /// says is in the way (and whether Merge is on) follows what you commit or set aside
    /// meanwhile, without closing and opening it again.
    fn watch_merge_folder(&mut self, cx: &mut Context<Self>) {
        self.wt.merge_watch = self.wt.merge_watch.wrapping_add(1);
        let watch = self.wt.merge_watch;
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(MERGE_RECHECK).await;
            let watching = this.update(cx, |screen, cx| screen.recheck_merge_folder(watch, cx)).unwrap_or(false);
            if !watching {
                break;
            }
        })
        .detach();
    }

    /// Takes the folder check from a fresh read into the open sheet; false once the sheet
    /// is closed or opened again (that opening has its own watch).
    fn recheck_merge_folder(&mut self, watch: u64, cx: &mut Context<Self>) -> bool {
        if self.wt.merge.is_none() || watch != self.wt.merge_watch {
            return false;
        }
        let Some(fresh) = self.ports.worktree.merge_sheet() else { return true };
        if let Some(sheet) = self.wt.merge.as_mut() {
            if sheet.ready != fresh.ready {
                sheet.ready = fresh.ready;
                cx.notify();
            }
        }
        true
    }

    /// Something in the merge sheet was pressed.
    pub(super) fn merge_act(&mut self, act: merge_sheet::Act, cx: &mut Context<Self>) {
        if self.wt.multi_merge.is_some() {
            return self.multi_merge_act(act, cx);
        }
        let Some(sheet) = self.wt.merge.as_mut() else { return };
        match act {
            merge_sheet::Act::Pick(choice) => sheet.pick(choice),
            merge_sheet::Act::Remove => sheet.remove_after = !sheet.remove_after,
            merge_sheet::Act::Cancel => self.wt.merge = None,
            merge_sheet::Act::Toggle(_) => {}
            merge_sheet::Act::UpdateFromBase => {
                self.wt.merge = None;
                self.update_from_base(cx);
            }
            // Enter while something in your folder is in the way: the sheet already says what.
            merge_sheet::Act::Run if !sheet.can_run() => {}
            merge_sheet::Act::Run => {
                let (choice, remove) = (sheet.choice, sheet.remove_after);
                let Some(sheet) = self.wt.merge.take() else { return };
                let done = self.ports.worktree_actions.merge(choice, remove);
                let session = self.transcript.head().id;
                cx.spawn(async move |this, cx| {
                    let result = done.await;
                    let _ = this.update(cx, |screen, cx| {
                        let said = match result {
                            Ok(Merged::Pushed { url }) => {
                                if let Some(url) = &url {
                                    cx.open_url(url);
                                }
                                done_banner(sheet.pushed(url.is_some()))
                            }
                            Ok(Merged::Landed { removed }) => done_banner(sheet.landed(choice, removed)),
                            Err(error) => failed(error.to_string()),
                        };
                        screen.wt.error.set(session, Some(said));
                        screen.refresh(cx);
                    });
                })
                .detach();
            }
        }
        cx.notify();
    }

    /// The merge sheet over a scrim, when it is open.
    pub(super) fn merge_overlay(&self, layout: &crate::domain::layout::ChatLayout, t: &Waffle, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.wt.multi_merge.is_some() {
            return self.multi_merge_overlay(layout, t, cx);
        }
        let sheet = self.wt.merge.as_ref()?;
        let this = cx.entity().downgrade();
        let act: merge_sheet::OnAct = Rc::new(move |act, _, cx| {
            let _ = this.update(cx, |screen, cx| screen.merge_act(act, cx));
        });
        let width = merge_sheet::WIDTH.min(layout.width - 48.0);
        let close: waffle::dialog::OnScrim = {
            let act = Rc::clone(&act);
            Box::new(move |window: &mut Window, cx: &mut App| act(merge_sheet::Act::Cancel, window, cx))
        };
        let body = div().size_full().flex().items_center().justify_center().p(px(24.0)).child(merge_sheet(sheet, width, &act, t));
        Some(waffle::dialog::scrim_layer("merge", body, Some(close), t).into_any_element())
    }

    /// The key context the screen sets: the merge sheet or the rewind bar add theirs.
    pub(super) fn key_contexts(&self) -> String {
        let mut contexts = String::from(super::super::keys::CONTEXT);
        if self.merging() {
            contexts.push(' ');
            contexts.push_str(command::catalog::MERGE_SHEET);
        }
        if self.wt.rewinding.is_some() {
            contexts.push(' ');
            contexts.push_str(command::catalog::REWIND_BAR);
        }
        contexts
    }

    /// Whether a merge sheet is open.
    pub(super) fn merging(&self) -> bool {
        self.wt.merge.is_some() || self.wt.multi_merge.is_some()
    }

    /// The rewind bar in place of the box, while it is open.
    pub(super) fn rewind_bar(&self, compact: bool, t: &Waffle, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (turn, plan) = self.wt.rewinding.as_ref()?;
        let time = self.transcript.turns().get(*turn).map(|t| t.ask.at.label(self.h24)).unwrap_or_default();
        Some(rewinding::rewind_bar(plan, *turn, &time, compact, &self.turn_keys(cx), &Self::on_turn(cx), t))
    }

    /// Opens the state a design frame shows.
    pub(super) fn open_worktree_frame(&mut self, frame: Frame, window: &mut Window, cx: &mut Context<Self>) {
        self.wt.framed = true;
        match frame {
            Frame::Menu => self.wt.menu = Some(1),
            Frame::Merge | Frame::MergeBehind | Frame::MultiMerge | Frame::MultiMergeBehind => self.open_merge(window, cx),
            Frame::MultiMenu => self.wt.menu = Some(0),
            Frame::Multi | Frame::MultiNew => {}
            Frame::Tools => {
                self.wt.tools = Some(3);
                self.scroll_to_turn = Some(3);
            }
            Frame::Outline => {
                self.scroll_to_turn = Some(3);
                self.outline.update(cx, |outline, cx| outline.show(Some(3), cx));
            }
            Frame::Preview | Frame::PreviewOutside => {
                self.scroll_to_turn = Some(3);
                self.begin_rewind(3, cx);
            }
            Frame::Done | Frame::Fork | Frame::Undo | Frame::Branch | Frame::New => {}
            Frame::Reroute => {}
            Frame::RerouteOpen => {
                if let Some(turn) = self.transcript.turns().iter().find(|turn| turn.reply.as_ref().is_some_and(|r| r.steps.iter().any(|s| matches!(s, crate::domain::transcript::Step::Reroute(_))))).map(|turn| turn.id) {
                    Rc::make_mut(&mut self.wt.asides).toggle(turn);
                }
            }
            Frame::RerouteKept => {}
        }
        cx.notify();
    }

    /// Toggles the open reroute note of `turn`.
    pub(super) fn toggle_aside(&mut self, turn: TurnId, cx: &mut Context<Self>) {
        Rc::make_mut(&mut self.wt.asides).toggle(turn);
        self.built = None;
        cx.notify();
    }
}
