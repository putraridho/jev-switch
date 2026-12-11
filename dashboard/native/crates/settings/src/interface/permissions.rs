//! Permissions: the rules in plain words, the details, the add form, and removing with Undo,
//! drawn with the Workspace pattern.

use std::sync::Arc;

use gpui::{div, prelude::*, Context, SharedString, Window};
use waffle::px;
use waffle::button::Look;
use waffle::seg::{seg, SegLook};
use waffle::Waffle;

use super::screen::SettingsScreen;
use super::workspace::{action, code, dl, field_box, form_field, prose, radios, DetailView, GroupView, MenuItem, RowView, Run, WsPage};
use crate::application::workspace::Change;
use crate::domain::layout::Layout;
use crate::domain::page::Page;
use crate::domain::permissions::{build, match_choices, Filter, Group, NewKind, Rule, PROJECT_FILE, READ_ONLY_NOTE, REMOVE_NOTE};
use crate::domain::workspace::{add_title, grouped, Catalog, Listed, Side};

/// The rules the page lists, by group, as filtered.
pub(super) fn visible<'a>(catalog: &'a Catalog, index: usize, needle: Option<&str>) -> Vec<(Group, Vec<&'a Rule>)> {
    let filter = Filter::ALL.get(index).copied().unwrap_or(Filter::All);
    grouped(&catalog.rules, &Group::ALL, |r| r.group, |r| filter.keeps(r) && needle.is_none_or(|n| r.matches(n)))
}

impl SettingsScreen {
    fn rule(&self, text: &str) -> Option<&Rule> {
        self.workspace.catalog.as_ref()?.rules.iter().find(|r| &*r.text == text)
    }

    pub(super) fn perms_segments(&self, catalog: &Catalog) -> Vec<String> {
        Filter::ALL.iter().map(|f| f.label(&catalog.rules)).collect()
    }

    pub(super) fn perms_groups(&self, catalog: &Catalog, needle: Option<&str>, l: &Layout, t: &Waffle) -> Vec<GroupView> {
        let filter = self.workspace.list(WsPage::Perms).filter;
        let places = &self.workspace.places;
        visible(catalog, filter, needle)
            .into_iter()
            .map(|(group, rules)| GroupView {
                title: group.title(),
                tag: (!group.editable()).then_some("Read only"),
                file: (!l.compact()).then_some(group.file()),
                purpose: group.purpose(),
                rows: rules
                    .into_iter()
                    .map(|r| RowView {
                        key: Arc::clone(&r.text),
                        mark: None,
                        name: SharedString::from(r.text.to_string()),
                        chips: Vec::new(),
                        sub: div().flex().min_w_0().child(div().flex_none().child(r.plain(places))).child(div().min_w_0().truncate().text_color(t.faint).child(format!(" · {}", r.note()))).into_any_element(),
                        actions: Vec::new(),
                        menu: r.group.editable(),
                        dim: !r.group.editable(),
                    })
                    .collect(),
            })
            .collect()
    }

    /// Takes the rule out at once; the toast offers Undo.
    fn remove_rule(&mut self, text: Arc<str>, cx: &mut Context<Self>) {
        let Some(rule) = self.rule(&text).cloned() else { return };
        self.apply(
            Change::RemoveRule(text),
            move |screen, answer, cx| {
                if answer.is_ok() {
                    if let Some(c) = screen.workspace.catalog.as_mut() {
                        c.rules.retain(|r| r.text != rule.text);
                    }
                    let words = rule.removed();
                    screen.toast(words, Some(rule), cx);
                }
            },
            cx,
        );
    }

    /// Puts a removed rule back (Undo).
    pub(super) fn restore_rule(&mut self, rule: Rule, cx: &mut Context<Self>) {
        self.workspace.toast = None;
        self.add_rule(rule, cx);
    }

    fn add_rule(&mut self, rule: Rule, cx: &mut Context<Self>) {
        let key = Arc::clone(&rule.text);
        let kept = rule.clone();
        self.apply(
            Change::AddRule(rule),
            move |screen, answer, _| {
                if answer.is_ok() {
                    if let Some(c) = screen.workspace.catalog.as_mut() {
                        if !c.rules.iter().any(|r| r.text == kept.text) {
                            let at = c.rules.iter().rposition(|r| r.group == kept.group).map_or(c.rules.len(), |i| i + 1);
                            c.rules.insert(at, kept);
                        }
                    }
                    screen.workspace.list_mut(WsPage::Perms).show(Side::Item(key));
                }
            },
            cx,
        );
    }

    pub(super) fn perms_menu(&self, key: &Arc<str>) -> Vec<MenuItem> {
        let text = Arc::clone(key);
        vec![MenuItem {
            label: "Remove rule",
            danger: true,
            act: Box::new(self.workspace.act(move |screen, _, cx| {
                screen.workspace.menu = None;
                screen.remove_rule(Arc::clone(&text), cx);
            })),
        }]
    }

    pub(super) fn perms_detail(&self, key: &str, l: &Layout, t: &Waffle) -> Option<DetailView> {
        let r = self.rule(key)?;
        let places = &self.workspace.places;
        let (before, plain, after) = r.sentence(places);
        let sentence = div().py(px(12.0)).px(px(14.0)).rounded(px(8.0)).bg(t.desk).text_size(px(14.0)).line_height(px(21.0)).child(prose(&[(Run::Plain, before), (Run::Bold, &plain), (Run::Plain, after)], t.ink));
        let (code_part, words) = r.matches_line(places);
        let mut rows = vec![
            ("Kind", div().child(r.kind()).into_any_element()),
            ("Matches", div().flex().flex_wrap().items_baseline().child(code(code_part, 12.0)).child(words).into_any_element()),
        ];
        if let Some(added) = r.added_line() {
            rows.push(("Added", div().child(added).into_any_element()));
        }
        rows.push(("Saved in", code(r.group.file(), 12.0).into_any_element()));
        let editable = r.group.editable();
        let note = div().text_size(px(12.0)).line_height(px(18.0)).text_color(t.muted).child(if editable { REMOVE_NOTE } else { READ_ONLY_NOTE });
        let footer = if editable {
            let (remove, edit) = (Arc::clone(&r.text), r.clone());
            vec![
                action("ws-rule-remove", "Remove rule", Look::Danger, t).on_click(self.workspace.act(move |screen, _, cx| screen.remove_rule(Arc::clone(&remove), cx))),
                action("ws-rule-edit", "Edit", Look::Default, t).on_click(self.workspace.act(move |screen, window, cx| screen.edit_rule(&edit, window, cx))),
            ]
        } else {
            Vec::new()
        };
        Some(DetailView { title: SharedString::from(r.text.to_string()), mono: true, body: vec![sentence.into_any_element(), dl(rows, l, t), note.into_any_element()], footer, push_first: true })
    }

    /// Edit: the add form, filled in from the rule; saving replaces it.
    fn edit_rule(&mut self, rule: &Rule, window: &mut Window, cx: &mut Context<Self>) {
        use crate::domain::permissions::Allows;
        let (kind, text, any) = match rule.allows() {
            Allows::Command { command, any } => (0, command.to_owned(), any),
            Allows::Edit(folder) => (1, folder.to_owned(), true),
            Allows::Read(folder) => (2, folder.to_owned(), true),
            Allows::Other(tool) => (0, tool.to_owned(), true),
        };
        let f = &mut self.workspace.forms;
        f.rule_kind = kind;
        f.rule_any = any;
        f.rule_text.update(cx, |field, cx| field.set_text(&text, window, cx));
        self.workspace.list_mut(WsPage::Perms).show(Side::Add);
    }

    pub(super) fn perms_add(&mut self, l: &Layout, t: &Waffle, window: &mut Window, cx: &mut Context<Self>) -> DetailView {
        let compact = l.compact();
        let f = &self.workspace.forms;
        let (kind_i, any, field) = (f.rule_kind, f.rule_any, f.rule_text.clone());
        let kind = NewKind::ALL.get(kind_i).copied().unwrap_or(NewKind::Command);
        let text = field.read(cx).text().to_owned();
        let labels: Vec<&str> = NewKind::ALL.iter().map(|k| k.label(compact)).collect();
        let kinds = seg("ws-rule-kind", &labels, kind_i, SegLook { height: Some(32.0), mono: false, full: true }, self.workspace.choose(|screen, i| screen.workspace.forms.rule_kind = i), t);
        let built = build(kind, &text, any, &self.workspace.places);
        let mut body = vec![form_field("Allow without asking", kinds, None, t), form_field(kind.field(), field_box(&field, 32.0, false, true, None, window, t, cx), None, t)];
        if kind == NewKind::Command {
            let choices = match_choices(&text);
            let items: Vec<(&str, String)> = choices.iter().map(|(n, d)| (*n, d.clone())).collect();
            body.push(form_field("Match", radios("ws-rule-match", &items, usize::from(!any), self.workspace.choose(|screen, i| screen.workspace.forms.rule_any = i == 0), t), None, t));
        }
        let shown = built.clone().unwrap_or_else(|| build(kind, "npm test", any, &self.workspace.places).unwrap_or_default());
        body.push(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .py(px(10.0))
                .px(px(12.0))
                .rounded(px(8.0))
                .bg(t.desk)
                .child(div().text_size(px(12.0)).text_color(t.muted).child("Saved as"))
                .child(code(shown, 13.0).when(built.is_none(), |c| c.text_color(t.faint)))
                .child(div().flex().items_baseline().gap(px(4.0)).text_size(px(12.0)).text_color(t.muted).child("in").child(code(PROJECT_FILE, 12.0)))
                .into_any_element(),
        );
        let add = action("ws-add-rule", "Add rule", Look::Primary, t).when(built.is_none(), |b| b.opacity(0.5)).when_some(built, |b, text| {
            let group = if kind == NewKind::Read && text.contains("//") && !text.contains(&*self.workspace.places.folder) { Group::Folders } else { Group::Project };
            let rule = Rule { text: text.into(), group, added: None };
            let field = field.clone();
            b.on_click(self.workspace.act(move |screen, window, cx| {
                screen.add_rule(rule.clone(), cx);
                field.update(cx, |f, cx| f.set_text("", window, cx));
            }))
        });
        let cancel = action("ws-add-cancel", "Cancel", Look::Text, t).px(px(8.0)).on_click(self.workspace.act(|screen, _, _| screen.workspace.close_side(WsPage::Perms)));
        DetailView { title: add_title(Page::Permissions, compact).into(), mono: false, body, footer: vec![cancel, add], push_first: false }
    }
}
