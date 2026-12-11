//! Skills: the rows with their switches, the details, the add form and the removal question,
//! drawn with the Workspace pattern.

use waffle::focus::FocusRing as _;
use std::sync::Arc;

use gpui::{div, prelude::*, AnyElement, Context, Div, FontWeight, SharedString, Window};
use waffle::zoom::Borders;
use waffle::px;
use waffle::button::Look;
use waffle::seg::{seg, SegLook};
use waffle::switch::switch;
use waffle::tag::chip;
use waffle::Waffle;

use super::screen::SettingsScreen;
use super::workspace::{action, banner, code, dl, field_box, form_field, prose, radios, DetailView, GroupView, MenuItem, Removal, RowView, Run, WsPage};
use crate::application::workspace::Change;
use crate::domain::layout::Layout;
use crate::domain::page::Page;
use crate::domain::skills::{found_line, front_matter, AddTo, Filter, Group, Scope, Skill, OFFERED, REMOVE_BODY};
use crate::domain::workspace::{add_title, grouped, Catalog, Listed, Side};

/// The skills the page lists, by group, as filtered.
pub(super) fn visible<'a>(catalog: &'a Catalog, index: usize, needle: Option<&str>) -> Vec<(Group, Vec<&'a Skill>)> {
    let filter = Filter::ALL.get(index).copied().unwrap_or(Filter::All);
    grouped(&catalog.skills, &Group::ALL, |s| s.scope.group(), |s| filter.keeps(s) && needle.is_none_or(|n| s.matches(n)))
}

impl SettingsScreen {
    fn skill(&self, name: &str) -> Option<&Skill> {
        self.workspace.catalog.as_ref()?.skills.iter().find(|s| &*s.name == name)
    }

    pub(super) fn skills_segments(&self, catalog: &Catalog) -> Vec<String> {
        Filter::ALL.iter().map(|f| f.label(&catalog.skills)).collect()
    }

    pub(super) fn skills_banner(&self, t: &Waffle) -> Option<Div> {
        let reloaded = self.workspace.reloaded.as_ref()?;
        let dismiss = div()
            .id("ws-banner-dismiss")
            .focus_ring(waffle::focus::Ring::inside(t))
            .flex_none()
            .text_size(px(13.0))
            .underline()
            .whitespace_nowrap()
            .cursor_pointer()
            .on_click(self.workspace.act(|screen, _, _| screen.workspace.reloaded = None))
            .child("Dismiss");
        let words = div().flex().child(div().flex_none().font_weight(FontWeight::BOLD).text_color(t.added).child("✓\u{a0}")).child(div().flex_1().child(reloaded.banner()));
        Some(banner(words, t.added, Some(dismiss.into_any_element()), t))
    }

    pub(super) fn skills_groups(&self, catalog: &Catalog, needle: Option<&str>, l: &Layout, t: &Waffle) -> Vec<GroupView> {
        let filter = self.workspace.list(WsPage::Skills).filter;
        visible(catalog, filter, needle)
            .into_iter()
            .map(|(group, skills)| GroupView {
                title: group.title(),
                tag: None,
                file: group.file().filter(|_| !l.compact()),
                purpose: group.purpose(),
                rows: skills.into_iter().map(|s| self.skill_row(s, l, t)).collect(),
            })
            .collect()
    }

    /// A switch that offers the skill to models, or stops.
    fn offer_switch(&self, s: &Skill, id: String, t: &Waffle) -> gpui::Stateful<Div> {
        let name = Arc::clone(&s.name);
        let on = s.on;
        let act = self.workspace.act(move |screen, _, cx| screen.set_skill(Arc::clone(&name), !on, cx));
        switch(id, on, t).on_click(move |event, window, cx| {
            cx.stop_propagation();
            act(event, window, cx);
        })
    }

    fn skill_row(&self, s: &Skill, l: &Layout, t: &Waffle) -> RowView {
        let changed = self.workspace.reloaded.as_ref().is_some_and(|r| r.changed(&s.name));
        let chips = if changed {
            vec![chip("◆ Changed", t.stale, t).into_any_element()]
        } else if let Scope::Plugin(name) = &s.scope {
            vec![chip(name.to_string(), t.muted, t).into_any_element()]
        } else {
            Vec::new()
        };
        let sub = match s.problem() {
            Some(problem) => div().text_color(t.alert).child(format!("✗ {problem}")),
            None => div().when(!s.on, |d| d.opacity(0.7)).child(s.description.to_string()),
        };
        RowView {
            key: Arc::clone(&s.name),
            mark: None,
            name: SharedString::from(s.name.to_string()),
            chips,
            sub: sub.into_any_element(),
            actions: vec![self.offer_switch(s, format!("ws-skill-on-{}", s.name), t).into_any_element()],
            menu: !l.compact(),
            dim: false,
        }
    }

    /// Offers the skill to models, or stops; on refusal the switch goes back.
    fn set_skill(&mut self, name: Arc<str>, on: bool, cx: &mut Context<Self>) {
        let flip = |screen: &mut Self, name: &str, on: bool| {
            if let Some(skill) = screen.workspace.catalog.as_mut().and_then(|c| c.skills.iter_mut().find(|s| &*s.name == name)) {
                skill.on = on;
            }
        };
        flip(self, &name, on);
        let key = Arc::clone(&name);
        self.apply(Change::SetSkill { name, on }, move |screen, answer, _| if answer.is_err() { flip(screen, &key, !on) }, cx);
    }

    pub(super) fn skills_menu(&self, key: &Arc<str>) -> Vec<MenuItem> {
        let Some(skill) = self.skill(key) else { return Vec::new() };
        let mut items = Vec::new();
        let (name, on) = (Arc::clone(key), skill.on);
        items.push(MenuItem {
            label: if on { "Turn off" } else { "Turn on" },
            danger: false,
            act: Box::new(self.workspace.act(move |screen, _, cx| {
                screen.workspace.menu = None;
                screen.set_skill(Arc::clone(&name), !on, cx);
            })),
        });
        if skill.removable() {
            let name = Arc::clone(key);
            items.push(MenuItem {
                label: "Remove skill…",
                danger: true,
                act: Box::new(self.workspace.act(move |screen, _, _| {
                    screen.workspace.menu = None;
                    screen.workspace.confirm = Some(Removal::Skill(Arc::clone(&name)));
                })),
            });
        }
        items
    }

    pub(super) fn skills_detail(&self, key: &str, l: &Layout, t: &Waffle) -> Option<DetailView> {
        let s = self.skill(key)?;
        let offered = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .py(px(10.0))
            .px(px(12.0))
            .rounded(px(8.0))
            .bg(t.desk)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .child(div().text_size(px(13.0)).font_weight(FontWeight::MEDIUM).child(OFFERED.0))
                    .child(div().text_size(px(12.0)).text_color(t.muted).child(OFFERED.1)),
            )
            .child(self.offer_switch(s, "ws-skill-detail-on".into(), t));
        let description = match s.problem() {
            Some(problem) => div().text_size(px(14.0)).line_height(px(21.0)).text_color(t.alert).child(format!("✗ {problem}")),
            None => div().text_size(px(14.0)).line_height(px(21.0)).child(s.description.to_string()),
        };
        let rows = vec![
            ("Lives in", code(s.path.to_string(), 12.0).into_any_element()),
            ("Scope", div().child(s.scope.words()).into_any_element()),
            ("Files", div().child(s.files_line()).into_any_element()),
        ];
        let text = div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(div().text_size(px(12.0)).text_color(t.muted).child("SKILL.md"))
            .child(
                div()
                    .py(px(10.0))
                    .px(px(12.0))
                    .rounded(px(8.0))
                    .border_w(1.0)
                    .border_color(t.rule)
                    .text_size(px(12.0))
                    .line_height(px(18.0))
                    .text_color(t.muted)
                    .font_family(waffle::theme::face::MONO)
                    .children(s.text.lines().map(|line| div().min_h(px(18.0)).child(line.to_owned()))),
            );
        let mut footer = Vec::new();
        if s.removable() {
            let name = Arc::clone(&s.name);
            footer.push(
                action("ws-skill-remove", "Remove skill…", Look::Danger, t).on_click(self.workspace.act(move |screen, _, _| screen.workspace.confirm = Some(Removal::Skill(Arc::clone(&name))))),
            );
        }
        let path = s.path.to_string();
        footer.push(action("ws-skill-folder", "Open folder", Look::Default, t).on_click(self.workspace.act(move |screen, _, cx| screen.open_folder(&path, cx))));
        Some(DetailView {
            title: SharedString::from(s.name.to_string()),
            mono: true,
            body: vec![offered.into_any_element(), description.into_any_element(), dl(rows, l, t), text.into_any_element()],
            push_first: s.removable(),
            footer,
        })
    }

    /// Opens `path` (`~` is the home folder) in the file manager.
    fn open_folder(&self, path: &str, cx: &mut Context<Self>) {
        let home = &self.workspace.places.home;
        let path = match path.strip_prefix('~') {
            Some(rest) => format!("{home}{rest}"),
            None if path.starts_with('/') => path.to_owned(),
            None => format!("{}/{path}", self.workspace.places.folder),
        };
        cx.open_with_system(std::path::Path::new(&path));
    }

    pub(super) fn skills_add(&mut self, l: &Layout, t: &Waffle, window: &mut Window, cx: &mut Context<Self>) -> DetailView {
        let path_field = self.workspace.forms.skill_path.clone();
        let path = path_field.read(cx).text().trim().to_owned();
        // Reads SKILL.md off the UI thread whenever the path changes.
        let read_for = self.workspace.forms.skill_read.as_ref().map(|(p, _)| p.as_str());
        if read_for != Some(path.as_str()) {
            self.workspace.forms.skill_read = Some((path.clone(), None));
            if !path.is_empty() {
                let source = self.workspace_source();
                let asked = path.clone();
                cx.spawn(async move |this, cx| {
                    let text = cx.background_spawn({
                        let asked = asked.clone();
                        async move { source.read_skill(&asked) }
                    })
                    .await;
                    let _ = this.update(cx, |screen, cx| {
                        if let Some((p, found)) = screen.workspace.forms.skill_read.as_mut() {
                            if *p == asked {
                                *found = text.ok().and_then(|t| front_matter(&t));
                                cx.notify();
                            }
                        }
                    });
                })
                .detach();
            }
        }
        let found = self.workspace.forms.skill_read.as_ref().and_then(|(_, f)| f.clone());
        let (line, ok) = found_line(found.as_ref());
        let help = (!path.is_empty()).then(|| div().text_color(if ok { t.added } else { t.alert }).child(line).into_any_element());
        let name = found.as_ref().map(|f| f.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| "strict-review".into());
        let from = self.workspace.forms.skill_from;
        let to = self.workspace.forms.skill_to;
        let from_seg = seg(
            "ws-skill-from",
            &["Folder or SKILL.md", "Git URL"],
            from,
            SegLook { height: Some(32.0), mono: false, full: true },
            self.workspace.choose(|screen, i| screen.workspace.forms.skill_from = i),
            t,
        );
        let browse = div().text_size(px(12.0)).text_color(t.muted).font_family(waffle::theme::face::SANS).child("Browse…").into_any_element();
        let choices: Vec<(&str, String)> = AddTo::ALL.iter().map(|a| a.words(&name)).collect();
        let preview = found.as_ref().filter(|_| ok).map(|f| {
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(div().text_size(px(12.0)).text_color(t.muted).child("Preview · SKILL.md"))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .p(px(12.0))
                        .rounded(px(8.0))
                        .bg(t.desk)
                        .child(code(f.name.clone(), 13.0).font_weight(FontWeight::MEDIUM))
                        .child(div().text_size(px(13.0)).text_color(t.muted).child(f.description.clone())),
                )
                .into_any_element()
        });
        let add = action("ws-add-skill", "Add skill", Look::Primary, t).when(!ok, |b| b.opacity(0.5)).when(ok, |b| {
            let to = AddTo::ALL.get(to).copied().unwrap_or(AddTo::Project);
            let change = Change::AddSkill { from: path.clone(), name: name.clone(), to };
            let key: Arc<str> = name.clone().into();
            b.on_click(self.workspace.act(move |screen, _, cx| {
                let key = Arc::clone(&key);
                screen.apply(change.clone(), move |screen, answer, _| if answer.is_ok() { screen.workspace.list_mut(WsPage::Skills).show(Side::Item(key)) }, cx);
                screen.reload(cx);
            }))
        });
        let cancel = action("ws-add-cancel", "Cancel", Look::Text, t).px(px(8.0)).on_click(self.workspace.act(|screen, _, _| screen.workspace.close_side(WsPage::Skills)));
        let mut body = vec![
            form_field("From", from_seg, None, t),
            form_field("Folder or file", field_box(&path_field, 32.0, false, true, Some(browse), window, t, cx), help, t),
            form_field("Add to", radios("ws-skill-to", &choices, to, self.workspace.choose(|screen, i| screen.workspace.forms.skill_to = i), t), None, t),
        ];
        body.extend(preview);
        DetailView { title: add_title(Page::Skills, l.compact()).into(), mono: false, body, footer: vec![cancel, add], push_first: false }
    }

    pub(super) fn skills_removal(&self, name: &str, t: &Waffle) -> Option<(String, AnyElement, &'static str)> {
        let s = self.skill(name)?;
        let body = div().child(prose(&[(Run::Plain, REMOVE_BODY.0), (Run::Code, &s.path), (Run::Plain, REMOVE_BODY.1)], t.muted)).into_any_element();
        Some((s.remove_title(), body, "Move to trash"))
    }
}
