//! MCP servers: the rows, the details, the sign-in, the add form and the removal question,
//! drawn with the Workspace pattern.

use std::sync::Arc;

use gpui::{div, prelude::*, AnyElement, Context, Div, FontWeight, SharedString, Window};
use waffle::px;
use waffle::button::Look;
use waffle::seg::Choose;
use waffle::tag::chip;
use waffle::Waffle;

use super::parts::status;
use super::screen::SettingsScreen;
use super::workspace::{action, banner, code, dl, field_box, form_field, mark, mono_chip, prose, radios, spin, DetailView, GroupView, MenuItem, Removal, RowView, Run, WsPage};
use crate::application::workspace::{Change, NewServer};
use crate::domain::layout::Layout;
use crate::domain::mcp::{self, detect, detected, parse_env, suggest_name, valid_name, AddTo, Filter, Group, Server, State, Transport};
use crate::domain::page::Page;
use crate::domain::status::Health;
use crate::domain::workspace::{add_title, grouped, Catalog, Listed, Side};

/// The filter segment chosen, at this width.
fn filter(index: usize, l: &Layout) -> Filter {
    let all = Filter::at(l.width);
    all.get(index).copied().unwrap_or(Filter::All)
}

/// The servers the page lists, by group, as filtered.
pub(super) fn visible<'a>(catalog: &'a Catalog, index: usize, needle: Option<&str>, l: &Layout) -> Vec<(Group, Vec<&'a Server>)> {
    let filter = filter(index, l);
    grouped(&catalog.servers, &Group::ALL, |s| s.source.group(), |s| filter.keeps(s) && needle.is_none_or(|n| s.matches(n)))
}

impl SettingsScreen {
    fn server(&self, name: &str) -> Option<&Server> {
        self.workspace.catalog.as_ref()?.servers.iter().find(|s| &*s.name == name)
    }

    pub(super) fn mcp_segments(&self, catalog: &Catalog, l: &Layout) -> Vec<String> {
        Filter::at(l.width).iter().map(|f| f.label(&catalog.servers)).collect()
    }

    pub(super) fn mcp_banner(&self, t: &Waffle) -> Option<Div> {
        self.workspace.reloading.then(|| banner(mcp::RELOADING, t.ink, Some(spin(t).mt(px(7.0)).into_any_element()), t))
    }

    pub(super) fn mcp_groups(&self, catalog: &Catalog, needle: Option<&str>, l: &Layout, t: &Waffle) -> Vec<GroupView> {
        let filter = self.workspace.list(WsPage::Mcp).filter;
        let reloading = self.workspace.reloading;
        visible(catalog, filter, needle, l)
            .into_iter()
            .map(|(group, servers)| GroupView {
                title: group.title(),
                tag: None,
                file: group.file(),
                purpose: group.purpose(),
                rows: servers.into_iter().map(|s| self.mcp_row(s, reloading, l, t)).collect(),
            })
            .collect()
    }

    fn mcp_row(&self, s: &Server, reloading: bool, l: &Layout, t: &Waffle) -> RowView {
        let state = if reloading { &State::Checking } else { &s.state };
        let health = state.health();
        let line = if reloading { State::Checking.words() } else { s.line() };
        let color = match health {
            Health::Failed => t.alert,
            Health::NeedsYou => t.stale,
            _ => t.muted,
        };
        let chips = match s.source {
            mcp::Source::Provider(p) => vec![chip(p.name(), t.muted, t).into_any_element()],
            _ => Vec::new(),
        };
        let action = s.action().filter(|_| !reloading && !l.compact()).map(|a| {
            let name = Arc::clone(&s.name);
            let button = self.row_button(format!("ws-row-act-{}", s.name), a.label(), t);
            let act = self.workspace.act(move |screen, _, cx| match a {
                mcp::RowAction::SignIn => {
                    screen.workspace.list_mut(WsPage::Mcp).show(Side::SignIn(Arc::clone(&name)));
                    screen.start_sign_in(&name, cx);
                }
                mcp::RowAction::Retry => screen.check(Arc::clone(&name), cx),
            });
            button
                .on_click(move |event, window, cx| {
                    cx.stop_propagation();
                    act(event, window, cx);
                })
                .into_any_element()
        });
        RowView {
            key: Arc::clone(&s.name),
            mark: Some(mark(health, t)),
            name: SharedString::from(s.name.to_string()),
            chips,
            sub: div().text_color(color).child(line).into_any_element(),
            actions: action.into_iter().collect(),
            menu: true,
            dim: false,
        }
    }

    pub(super) fn mcp_menu(&self, key: &Arc<str>) -> Vec<MenuItem> {
        let Some(server) = self.server(key) else { return Vec::new() };
        let mut items = Vec::new();
        let name = Arc::clone(key);
        items.push(MenuItem {
            label: "↻ Reload",
            danger: false,
            act: Box::new(self.workspace.act(move |screen, _, cx| {
                screen.workspace.menu = None;
                screen.check(Arc::clone(&name), cx);
            })),
        });
        if server.transport != Transport::BuiltIn {
            let target = server.target.to_string();
            items.push(MenuItem {
                label: "Copy command",
                danger: false,
                act: Box::new(self.workspace.act(move |screen, _, cx| {
                    screen.workspace.menu = None;
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(target.clone()));
                })),
            });
        }
        if server.removable() {
            let name = Arc::clone(key);
            items.push(MenuItem {
                label: "Remove server…",
                danger: true,
                act: Box::new(self.workspace.act(move |screen, _, _| {
                    screen.workspace.menu = None;
                    screen.workspace.confirm = Some(Removal::Server(Arc::clone(&name)));
                })),
            });
        }
        items
    }

    /// "Runs" and "Defined in" rows.
    fn where_rows(&self, s: &Server, t: &Waffle) -> (AnyElement, AnyElement) {
        let runs = code(s.target.to_string(), 12.0).into_any_element();
        let defined = div()
            .flex()
            .flex_wrap()
            .items_baseline()
            .children(s.source.file().map(|f| code(f, 12.0)))
            .child(div().child(match s.source.file() {
                Some(_) => format!(" · {}", s.defined_by()),
                None => s.defined_by().to_owned(),
            }))
            .into_any_element();
        let _ = t;
        (runs, defined)
    }

    pub(super) fn mcp_detail(&self, key: &str, l: &Layout, t: &Waffle) -> Option<DetailView> {
        let s = self.server(key)?;
        let health = s.state.health();
        let state = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(10.0))
            .child(if s.state == State::Checking { div().flex().items_center().gap(px(8.0)).text_size(px(13.0)).child(spin(t)).child(s.state.words()) } else { status(health, s.state.words(), t) })
            .children(s.checked().map(|c| div().text_size(px(12.0)).text_color(t.muted).child(c)));
        let (runs, defined) = self.where_rows(s, t);
        let rows = vec![("Runs", runs), ("Type", div().child(s.transport.name()).into_any_element()), ("Defined in", defined), ("Used by", div().child(s.used_by.to_string()).into_any_element())];
        let tools = div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(div().text_size(px(12.0)).text_color(t.muted).child(format!("Tools · {}", s.tool_count)))
            .child(div().flex().flex_wrap().gap(px(6.0)).children(s.tools.iter().map(|tool| mono_chip(tool.to_string(), t))).children(s.more_tools().map(|m| chip(m, t.muted, t))));
        let name = Arc::clone(&s.name);
        let mut footer = Vec::new();
        if s.removable() {
            let name = Arc::clone(&name);
            footer.push(action("ws-detail-remove", "Remove server…", Look::Danger, t).on_click(self.workspace.act(move |screen, _, _| {
                screen.workspace.confirm = Some(Removal::Server(Arc::clone(&name)));
            })));
        }
        footer.push(action("ws-detail-reload", "↻ Reload", Look::Default, t).on_click(self.workspace.act(move |screen, _, cx| screen.check(Arc::clone(&name), cx))));
        Some(DetailView {
            title: SharedString::from(s.name.to_string()),
            mono: true,
            body: vec![state.into_any_element(), dl(rows, l, t), if s.tool_count > 0 { tools.into_any_element() } else { div().into_any_element() }],
            push_first: s.removable(),
            footer,
        })
    }

    pub(super) fn mcp_sign_in(&self, key: &str, l: &Layout, t: &Waffle) -> Option<DetailView> {
        let s = self.server(key)?;
        let (runs, defined) = self.where_rows(s, t);
        let waiting = div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .p(px(14.0))
            .rounded(px(8.0))
            .bg(t.desk)
            .child(div().text_size(px(14.0)).font_weight(FontWeight::SEMIBOLD).child(format!("Sign in to {}", s.name)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(13.0))
                    .line_height(px(20.0))
                    .text_color(t.muted)
                    .child(spin(t).flex_none())
                    .child(format!("Opened {}'s sign-in page in your browser. Waiting for you to finish there…", s.name)),
            )
            .child(div().text_size(px(13.0)).underline().child("Open the page again"));
        let name = Arc::clone(&s.name);
        let cancel_name = Arc::clone(&s.name);
        let footer = vec![
            action("ws-signin-cancel", "Cancel", Look::Text, t)
                .px(px(8.0))
                .on_click(self.workspace.act(move |screen, _, _| screen.workspace.list_mut(WsPage::Mcp).show(Side::Item(Arc::clone(&cancel_name))))),
            action("ws-signin-check", "I've signed in · check again", Look::Primary, t).on_click(self.workspace.act(move |screen, _, cx| {
                screen.check(Arc::clone(&name), cx);
                screen.workspace.list_mut(WsPage::Mcp).show(Side::Item(Arc::clone(&name)));
            })),
        ];
        Some(DetailView {
            title: SharedString::from(s.name.to_string()),
            mono: true,
            body: vec![
                status(Health::NeedsYou, State::NeedsSignIn.words(), t).into_any_element(),
                waiting.into_any_element(),
                dl(vec![("Runs", runs), ("Defined in", defined)], l, t),
                div().text_size(px(12.0)).line_height(px(18.0)).text_color(t.muted).child(mcp::SIGN_IN_NOTE).into_any_element(),
            ],
            footer,
            push_first: false,
        })
    }

    pub(super) fn mcp_add(&mut self, l: &Layout, t: &Waffle, window: &mut Window, cx: &mut Context<Self>) -> DetailView {
        let f = &self.workspace.forms;
        let (target_field, name_field, env_field) = (f.server_target.clone(), f.server_name.clone(), f.server_env.clone());
        let target = target_field.read(cx).text().to_owned();
        // The name follows what was pasted until the user types one of their own.
        let suggestion = suggest_name(&target);
        let name_now = name_field.read(cx).text().to_owned();
        if (name_now.is_empty() || name_now == self.workspace.forms.suggested) && name_now != suggestion {
            name_field.update(cx, |field, cx| field.set_text(&suggestion, window, cx));
        }
        self.workspace.forms.suggested = suggestion;
        let name = name_field.read(cx).text().trim().to_owned();
        let env = parse_env(env_field.read(cx).text());
        let to = self.workspace.forms.server_to;
        let detected = detected(&target);
        let target_help = div()
            .child("Paste an https:// URL (HTTP server) or the command that starts it. ")
            .children(detected.map(|d| div().text_color(t.added).child(d)))
            .into_any_element();
        let name_bad = !name.is_empty() && !valid_name(&name);
        let name_help = div().when(name_bad, |d| d.text_color(t.alert)).child("Filled in from what you pasted. Letters, digits and - only.").into_any_element();
        let env_help = match &env {
            Err(why) => div().text_color(t.alert).child(why.clone()),
            Ok(_) => div().child("KEY=value, one per line. Values are saved as written."),
        }
        .into_any_element();
        let pick: Choose = self.workspace.choose(|screen, i| screen.workspace.forms.server_to = i);
        let choices: Vec<(&str, String)> = AddTo::ALL.iter().map(|a| (a.words().0, a.words().1.to_owned())).collect();
        let ready = detect(&target).is_some() && valid_name(&name) && env.is_ok();
        let add = action("ws-add-server", "Add server", Look::Primary, t).when(!ready, |b| b.opacity(0.5)).when(ready, |b| {
            let new = NewServer { name: name.clone(), target: target.trim().to_owned(), to: AddTo::ALL.get(to).copied().unwrap_or(AddTo::Project), env: env.clone().unwrap_or_default() };
            b.on_click(self.workspace.act(move |screen, window, cx| screen.add_server(new.clone(), window, cx)))
        });
        let cancel = action("ws-add-cancel", "Cancel", Look::Text, t).px(px(8.0)).on_click(self.workspace.act(|screen, _, _| screen.workspace.close_side(WsPage::Mcp)));
        let env_box = field_box(&env_field, 56.0, false, true, None, window, t, cx).items_start().py(px(8.0)).text_size(px(12.0));
        DetailView {
            title: add_title(Page::Mcp, l.compact()).into(),
            mono: false,
            body: vec![
                form_field("URL or command", field_box(&target_field, 32.0, false, true, None, window, t, cx), Some(target_help), t),
                form_field("Name", field_box(&name_field, 32.0, false, true, None, window, t, cx), Some(name_help), t),
                form_field("Add to", radios("ws-server-to", &choices, to, pick, t), None, t),
                form_field("Environment (optional)", env_box, Some(env_help), t),
                div().text_size(px(12.0)).line_height(px(18.0)).text_color(t.muted).child("After saving, Flashboard checks it. Turns that are running keep their current tools.").into_any_element(),
            ],
            footer: vec![cancel, add],
            push_first: false,
        }
    }

    fn add_server(&mut self, new: NewServer, window: &mut Window, cx: &mut Context<Self>) {
        let name: Arc<str> = new.name.clone().into();
        self.apply(
            Change::AddServer(new),
            move |screen, answer, _| {
                if answer.is_ok() {
                    screen.workspace.list_mut(WsPage::Mcp).show(Side::Item(Arc::clone(&name)));
                    screen.workspace.forms.suggested.clear();
                    screen.workspace.reloaded = None;
                }
            },
            cx,
        );
        let f = &self.workspace.forms;
        for field in [f.server_target.clone(), f.server_name.clone(), f.server_env.clone()] {
            field.update(cx, |field, cx| field.set_text("", window, cx));
        }
        // Read again so the new server shows as the source has it.
        self.reload(cx);
    }

    pub(super) fn mcp_removal(&self, name: &str, t: &Waffle) -> Option<(String, AnyElement, &'static str)> {
        let s = self.server(name)?;
        let (before, file, after) = s.remove_body();
        let body = div().child(prose(&[(Run::Plain, &before), (Run::Code, file.unwrap_or_default()), (Run::Plain, after)], t.muted)).into_any_element();
        Some((s.remove_title(), body, "Remove server"))
    }
}
