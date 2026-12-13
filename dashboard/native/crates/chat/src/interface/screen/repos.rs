//! What the Chat screen does about a session across several repositories: the Working in
//! block in place of the Branch block, "+ Add a repository" (the system's folder picker), the
//! ⋯ menu and the merge sheet over every repository. The [`Repositories`] port does the work.
//!
//! [`Repositories`]: crate::application::repos::Repositories

use std::rc::Rc;

use changes::application::repos::MergedAll;
use changes::application::worktrees::Merged;
use changes::domain::repos::{update_prompt_in, MultiItem};
use changes::interface::merge_sheet::{self, multi_merge_sheet};
use changes::interface::multi_block::{self, add_repository, multi_block, multi_where_block};
use gpui::{div, prelude::*, AnyElement, App, ClipboardItem, Context, PathPromptOptions, SharedString, Window};
use waffle::{px, Waffle};

use super::ChatScreen;

impl ChatScreen {
    fn repos_act_handler(&self) -> Option<multi_block::OnAct> {
        let this = self.wt.me.clone()?;
        Some(Rc::new(move |act, window, cx| {
            let _ = this.update(cx, |screen, cx| screen.repos_act(act, window, cx));
        }))
    }

    /// The Working in block of a session across several repositories, or the list a new one
    /// edits; `None` with one repository.
    pub(super) fn repos_block(&self, t: &Waffle, cx: &App) -> Option<AnyElement> {
        let act = self.repos_act_handler()?;
        if let Some(view) = self.ports.repos.view() {
            let review = command::hint(cx, command::catalog::id::REVIEW_CHANGES).unwrap_or_default();
            let files = changes::domain::worktree::file_manager(command::keymap(cx).platform().is_mac(), command::keymap(cx).platform() == command::Platform::Windows);
            return Some(multi_block(&view, self.wt.menu, &review, files, &act, t));
        }
        let choosing = self.ports.repos.choosing()?;
        Some(multi_where_block(&choosing, &act, t))
    }

    /// "+ Add a repository" under a one-repository session's folder, when the port can add.
    pub(super) fn add_repository_link(&self, t: &Waffle) -> Option<AnyElement> {
        if !self.ports.repos.can_add() {
            return None;
        }
        let act = self.repos_act_handler()?;
        Some(add_repository(&act, t))
    }

    /// Something in the Working in block was pressed.
    fn repos_act(&mut self, act: multi_block::Act, window: &mut Window, cx: &mut Context<Self>) {
        use multi_block::Act;
        match act {
            Act::Review => self.open_changes(cx),
            Act::ReviewRepo(i) => match self.ports.repos.folder(i) {
                Some(folder) => self.open_changes_at(folder, cx),
                None => self.open_changes(cx),
            },
            Act::Merge => self.open_merge(window, cx),
            Act::Update(i) => self.update_repos(Some(i), cx),
            Act::Recreate(_) => self.fail_repos("Recreating a worktree is not available yet. The branch and its commits are safe.", cx),
            Act::Add => self.add_repository(cx),
            Act::Remove(i) => self.repos_work(self.ports.repos.take_out(i), cx),
            Act::ToggleMenu => self.toggle_menu(cx),
            Act::CloseMenu => {
                self.close_menu(cx);
            }
            Act::Menu(item) => {
                self.wt.menu = None;
                self.repos_menu_item(item, cx);
            }
            Act::Choose(which) => {
                self.ports.repos.choose(which);
                cx.notify();
            }
            Act::Bring => {
                self.ports.repos.toggle_bring();
                cx.notify();
            }
        }
    }

    /// An item of the ⋯ menu.
    pub(super) fn repos_menu_item(&mut self, item: MultiItem, cx: &mut Context<Self>) {
        match item {
            MultiItem::UpdateAll => self.update_repos(None, cx),
            MultiItem::Open(i) => match self.ports.repos.folder(i) {
                Some(path) => cx.reveal_path(&path),
                None => self.fail_repos("There is no folder to open.", cx),
            },
            MultiItem::CopyPaths => {
                let view = self.ports.repos.view();
                let paths: Vec<String> = (0..view.map_or(0, |v| v.rows.len())).filter_map(|i| self.ports.repos.folder(i)).map(|p| p.display().to_string()).collect();
                cx.write_to_clipboard(ClipboardItem::new_string(paths.join("\n")));
            }
            MultiItem::TakeOut(i) => self.repos_work(self.ports.repos.take_out(i), cx),
        }
    }

    /// "Update jev-sync from main", or every repository with `None`: a turn that brings the
    /// base in.
    fn update_repos(&mut self, at: Option<usize>, cx: &mut Context<Self>) {
        let Some(view) = self.ports.repos.view() else { return };
        let names: Vec<String> = match at {
            Some(i) => view.rows.get(i).map(|row| vec![row.name.clone()]).unwrap_or_default(),
            None => view.rows.iter().filter(|row| row.mergeable()).map(|row| row.name.clone()).collect(),
        };
        self.publish_send = Some(update_prompt_in(&view.base, &names));
        cx.notify();
    }

    /// The system's folder picker, then the folder joins the session. A picker that fails to
    /// open, or answers with no folder on disk, says so instead of doing nothing.
    fn add_repository(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(SharedString::from("Add to this session")) });
        cx.spawn(async move |this, cx| {
            let folder = match picked.await {
                Ok(Ok(Some(paths))) => match paths.into_iter().next() {
                    Some(folder) => folder,
                    None => {
                        let _ = this.update(cx, |screen, cx| screen.fail("The folder picker didn't give back a folder on this computer.", cx));
                        return;
                    }
                },
                // Cancelled.
                Ok(Ok(None)) => return,
                Ok(Err(error)) => {
                    let _ = this.update(cx, |screen, cx| screen.fail(format!("Couldn't open the folder picker: {error}"), cx));
                    return;
                }
                Err(_) => return,
            };
            let _ = this.update(cx, |screen, cx| {
                let done = screen.ports.repos.add(folder);
                screen.repos_work(done, cx);
            });
        })
        .detach();
    }

    fn repos_work(&mut self, done: crate::application::worktree::Done<(), changes::application::worktrees::WorktreeError>, cx: &mut Context<Self>) {
        let session = self.transcript.head().id;
        cx.spawn(async move |this, cx| {
            let result = done.await;
            let _ = this.update(cx, |screen, cx| {
                screen.wt.error.set(session, result.err().map(|error| super::worktrees::failed(error.to_string())));
                screen.refresh(cx);
            });
        })
        .detach();
        cx.notify();
    }

    fn fail_repos(&mut self, text: &str, cx: &mut Context<Self>) {
        self.fail(text, cx);
    }

    // ---------- the merge sheet over every repository ----------

    /// Opens the sheet over every repository; false when the session has one.
    pub(super) fn open_multi_merge(&mut self) -> bool {
        match self.ports.repos.merge_sheet() {
            Some(sheet) => {
                self.wt.menu = None;
                self.wt.multi_merge = Some(sheet);
                true
            }
            None => false,
        }
    }

    /// Something in the sheet over every repository was pressed.
    pub(super) fn multi_merge_act(&mut self, act: merge_sheet::Act, cx: &mut Context<Self>) {
        let Some(sheet) = self.wt.multi_merge.as_mut() else { return };
        match act {
            merge_sheet::Act::Pick(choice) => sheet.pick(choice),
            merge_sheet::Act::Toggle(i) => sheet.toggle(i),
            merge_sheet::Act::Remove => sheet.remove_after = !sheet.remove_after,
            merge_sheet::Act::Cancel => self.wt.multi_merge = None,
            merge_sheet::Act::UpdateFromBase | merge_sheet::Act::Run if sheet.blocked().is_some() => {
                let name = sheet.blocked().map(|row| row.name.clone());
                self.wt.multi_merge = None;
                let at = name.and_then(|name| self.ports.repos.view().and_then(|view| view.rows.iter().position(|row| row.name == name)));
                self.update_repos(at, cx);
            }
            merge_sheet::Act::UpdateFromBase => {}
            merge_sheet::Act::Run => {
                if sheet.button().is_none() {
                    return;
                }
                let ticked: Vec<String> = sheet.ticked().into_iter().map(|row| row.name.clone()).collect();
                let (choice, remove) = (sheet.choice, sheet.remove_after);
                self.wt.multi_merge = None;
                let done = self.ports.repos.merge(ticked, choice, remove);
                let session = self.transcript.head().id;
                cx.spawn(async move |this, cx| {
                    let result = done.await;
                    let _ = this.update(cx, |screen, cx| {
                        let said = match result {
                            Ok(merged) => {
                                if let MergedAll::Each(each) = &merged {
                                    for (_, outcome) in each {
                                        if let Ok(Merged::Pushed { url: Some(url) }) = outcome {
                                            cx.open_url(url);
                                        }
                                    }
                                }
                                merged.summary().map(super::worktrees::failed)
                            }
                            Err(error) => Some(super::worktrees::failed(error.to_string())),
                        };
                        screen.wt.error.set(session, said);
                        screen.refresh(cx);
                    });
                })
                .detach();
            }
        }
        cx.notify();
    }

    /// The sheet over every repository, over a scrim, when it is open.
    pub(super) fn multi_merge_overlay(&self, layout: &crate::domain::layout::ChatLayout, t: &Waffle, cx: &mut Context<Self>) -> Option<AnyElement> {
        let sheet = self.wt.multi_merge.as_ref()?;
        let this = cx.entity().downgrade();
        let act: merge_sheet::OnAct = Rc::new(move |act, _, cx| {
            let _ = this.update(cx, |screen, cx| screen.multi_merge_act(act, cx));
        });
        let width = (merge_sheet::WIDTH + 40.0).min(layout.width - 48.0);
        let close: waffle::dialog::OnScrim = {
            let act = Rc::clone(&act);
            Box::new(move |window: &mut Window, cx: &mut App| act(merge_sheet::Act::Cancel, window, cx))
        };
        let body = div().size_full().flex().items_center().justify_center().p(px(24.0)).child(multi_merge_sheet(sheet, width, &act, t));
        Some(waffle::dialog::scrim_layer("merge", body, Some(close), t).into_any_element())
    }
}
