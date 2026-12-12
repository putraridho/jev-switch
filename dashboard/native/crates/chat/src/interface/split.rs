//! Chat's panels row and its compact usage sheet.
//!
//! [`PanelSplit`] lays the sessions column, the chat panel and the usage rail side by side as
//! [`ChatLayout`] says, with a [`Splitter`] on each resizable edge; it remembers the widths the
//! user picks and hands them to the owner to keep ([`PanelSplit::on_remember`]).
//! [`usage_sheet`] is the bottom sheet the compact top bar's Usage button opens; it and the
//! wide rail share [`usage_sections`], whose waffles are Usage's own.

use std::rc::Rc;

use gpui::{
    div, prelude::*, AnyElement, App, BoxShadow, Context, Div, Entity, FontWeight, SharedString, Stateful, Subscription, Task,
    Window,
};
use waffle::zoom::Borders;
use waffle::px;
use flashboard_usage::domain::waffle::{Waffle as Meter, SIDE};
use flashboard_usage::interface::meter::waffle as waffle_meter;
use waffle::hatch::hatch;
use waffle::split::{place, Edge, SplitEvent, Splitter, Stored, PERSIST_DELAY};
use waffle::text::{line_counts, serif, tracked};
use waffle::{face, Waffle};

use crate::domain::layout::{ChatLayout, Panel, PanelSizes, Rail, Sessions, Viewport};

/// Keeps the side panels' sizes (`Settings.panels`), called once a change settles.
pub type Remember = Rc<dyn Fn(PanelSizes, &mut App)>;

/// Closes a sheet.
pub type Close = Rc<dyn Fn(&mut Window, &mut App)>;

/// The panels row's state: the remembered sizes and the two handles. The owning view keeps
/// one and reaches it through the `slot` it gave [`PanelSplit::new`].
pub struct PanelSplit {
    sizes: PanelSizes,
    handles: [Entity<Splitter>; 2],
    shown: [f32; 2],
    remember: Option<Remember>,
    write: Option<Task<()>>,
    _subscriptions: [Subscription; 2],
}

const PANELS: [Panel; 2] = [Panel::Sessions, Panel::Rail];

fn edge(panel: Panel) -> Edge {
    match panel {
        Panel::Sessions => Edge::Start,
        Panel::Rail => Edge::End,
    }
}

impl PanelSplit {
    /// The row with the panels at `sizes`, for the view `V` that keeps it at `slot`.
    pub fn new<V: 'static>(sizes: PanelSizes, t: Waffle, cx: &mut Context<V>, slot: fn(&mut V) -> &mut PanelSplit) -> Self {
        let handles = PANELS.map(|panel| cx.new(|cx| Splitter::new(panel.limits(), edge(panel), panel.label(), t, cx)));
        let subscriptions = [0, 1].map(|index| {
            let panel = PANELS[index];
            cx.subscribe(&handles[index], move |view, _, event: &SplitEvent, cx| {
                let split = slot(view);
                let done = split.apply(panel, *event);
                if done {
                    split.write = Some(cx.spawn(async move |view, cx| {
                        cx.background_executor().timer(PERSIST_DELAY).await;
                        let _ = view.update(cx, |view, cx| {
                            let split = slot(view);
                            if let Some(remember) = split.remember.clone() {
                                remember(split.sizes, cx);
                            }
                        });
                    }));
                }
                cx.notify();
            })
        });
        Self { sizes, handles, shown: PANELS.map(|p| p.limits().min), remember: None, write: None, _subscriptions: subscriptions }
    }

    /// Calls `remember` with the sizes 250 ms after the last finished change.
    pub fn on_remember(mut self, remember: Remember) -> Self {
        self.remember = Some(remember);
        self
    }

    /// Installs a persistence callback after construction.
    pub fn set_remember(&mut self, remember: Remember) {
        self.remember = Some(remember);
    }

    /// Replaces the remembered sizes (for loading persisted settings on startup).
    pub fn set_sizes(&mut self, sizes: PanelSizes) {
        self.sizes = sizes;
    }

    /// The handle on `panel`'s edge (to focus it from a shortcut, or pin its look).
    pub fn handle(&self, panel: Panel) -> &Entity<Splitter> {
        &self.handles[usize::from(panel == Panel::Rail)]
    }

    /// The remembered sizes.
    pub fn sizes(&self) -> PanelSizes {
        self.sizes
    }

    /// The layout of a `viewport` window with these sizes.
    pub fn layout(&self, viewport: Viewport) -> ChatLayout {
        ChatLayout::at(viewport, self.sizes)
    }

    /// Folds `panel` away, or brings it back (Mod B), and remembers it at once.
    pub fn toggle_fold(&mut self, panel: Panel, cx: &mut App) {
        let stored = self.sizes.of(panel);
        self.sizes = self.sizes.with(panel, Stored { folded: !stored.folded, ..stored });
        if let Some(remember) = self.remember.clone() {
            remember(self.sizes, cx);
        }
    }

    /// Takes a handle's event; true when the change is finished (worth writing).
    fn apply(&mut self, panel: Panel, event: SplitEvent) -> bool {
        let index = usize::from(panel == Panel::Rail);
        let stored = self.sizes.of(panel);
        let (next, done) = match event {
            SplitEvent::Changed { split, done } => (stored.next(self.shown[index], split), done),
            SplitEvent::Reset => (Stored::reset(), true),
        };
        self.sizes = self.sizes.with(panel, next);
        done
    }

    /// The panels side by side as `l` says, each in its column with its rule, the handles on
    /// top. `sessions` is the column (or, folded at wide+ and at wide, the icon column);
    /// `rail` the rail (or medium's strip). Below medium both are left out.
    pub fn row(&mut self, l: &ChatLayout, sessions: Option<AnyElement>, conversation: AnyElement, rail: Option<AnyElement>, t: &Waffle, cx: &mut App) -> Div {
        let left = match l.sessions {
            Sessions::Column(width) => Some(width),
            Sessions::Icons => Some(crate::domain::layout::ICON_COLUMN),
            Sessions::Drawer(_) => None,
        };
        let right = match l.rail {
            Rail::Column(width) | Rail::Side(width) => Some(width),
            Rail::Strip => Some(crate::domain::layout::USAGE_STRIP),
            Rail::Folded | Rail::Sheet => None,
        };
        let mut row = div().relative().flex().flex_1().min_h_0().w_full();
        if let (Some(width), Some(sessions)) = (left, sessions) {
            row = row.child(column(width, t).border_r_w(1.0).child(sessions));
        }
        row = row.child(div().flex().flex_col().flex_1().min_w_0().h_full().child(conversation));
        if let (Some(width), Some(rail)) = (right, rail) {
            row = row.child(column(width, t).border_l_w(1.0).child(rail));
        }
        for handle in l.handles.into_iter().flatten() {
            let index = usize::from(handle.panel == Panel::Rail);
            self.shown[index] = handle.split.width;
            let entity = self.handles[index].clone();
            entity.update(cx, |splitter, _| splitter.set_frame(handle.split, handle.max, *t));
            row = row.child(place(entity, handle.x, handle.split.folded, edge(handle.panel)));
        }
        row
    }
}

/// A side panel's column: `width` px with its 1 px rule (the caller picks the side).
fn column(width: f32, t: &Waffle) -> Div {
    div().flex().flex_col().flex_none().w(px(width)).h_full().overflow_hidden().border_color(t.rule)
}

/// One provider in the usage summary.
#[derive(Clone, Debug, PartialEq)]
pub struct UsageRow {
    /// "Claude".
    pub name: SharedString,
    /// "Max 5x · 5-hour · 2h 10m", or why it can't be used ("Not signed in").
    pub line: SharedString,
    /// Its fullest window, drawn by Usage's waffle; `None` when there is no usage reading.
    pub meter: Option<Meter>,
    /// Whether this provider can answer turns (false draws the row hatched and muted).
    pub ready: bool,
    /// " · answering" after the name while it answers this turn.
    pub answering: bool,
}

/// A file this session changed.
#[derive(Clone, Debug, PartialEq)]
pub struct ChangedFile {
    /// Its path, short.
    pub path: SharedString,
    /// Lines added.
    pub added: u32,
    /// Lines removed.
    pub removed: u32,
}

/// What the usage summary shows: the folder, each provider's meter, and the session's changes.
#[derive(Clone, Debug, PartialEq)]
pub struct UsageSummary {
    /// The folder the session works in.
    pub folder: SharedString,
    /// "▸ 80% warning mark", beside the providers' heading.
    pub warning: SharedString,
    /// The providers, in the rail's order.
    pub providers: Vec<UsageRow>,
    /// The files changed in this session (none hides the section).
    pub changed: Vec<ChangedFile>,
    /// "4,212 in · 612 out so far".
    pub tokens: SharedString,
}

/// A caps label: 12 px muted, tracked 0.6.
fn caps(text: &str, t: &Waffle) -> Div {
    tracked(text, 12.0, 0.6, t.muted).line_height(px(18.0))
}

/// A path as the design writes it: italic, underlined, mono.
fn path(text: SharedString, t: &Waffle) -> Div {
    div()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .font_family(face::MONO)
        .text_size(px(13.0))
        .line_height(px(19.5))
        .italic()
        .underline()
        .text_color(t.ink)
        .child(text)
}

/// One provider row: Usage's waffle (`size` px), the name and line, the share in serif.
fn provider_row(row: &UsageRow, size: f32, t: &Waffle) -> Div {
    // A provider at its limit is hatched like one that is off, with its reset in alert.
    let hit = row.meter.is_some_and(|m| m.used >= 100);
    let off = !row.ready && !hit;
    let meter = row.meter.unwrap_or(Meter { used: 0, raised: false, stale: false, pending: false, warn_at: 80, critical_at: 95 });
    let dots = div().w(px(size)).h(px(size)).flex_none().overflow_hidden().bg(t.paper).child(waffle_meter(meter, size / SIDE as f32, false, t));
    let name = div()
        .flex()
        .items_end()
        .text_size(px(14.0))
        .line_height(px(21.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(if off { t.faint } else { t.ink })
        .child(row.name.clone())
        .when(row.answering, |name| {
            name.child(div().text_size(px(12.0)).font_weight(FontWeight::NORMAL).text_color(t.muted).child(" · answering"))
        });
    let words = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap(px(2.0))
        .child(name)
        .child(div().text_size(px(12.0)).line_height(px(18.0)).text_color(if hit { t.alert } else { t.muted }).overflow_hidden().whitespace_nowrap().text_ellipsis().child(row.line.clone()));
    div()
        .relative()
        .flex()
        .items_center()
        .gap(px(12.0))
        .py(px(6.0))
        .px(px(8.0))
        .mx(px(-8.0))
        .rounded(px(6.0))
        .when(row.answering, |r| r.bg(t.chip))
        .when(off || hit, |r| r.child(hatch(t.rule).absolute().inset_0()))
        .child(dots)
        .child(words)
        .children(row.meter.map(|m| {
            // The inline "%" makes the design's line box 6 px taller than the number's.
            div()
                .flex()
                .items_end()
                .pb(px(6.0))
                .text_color(if hit { t.alert } else { t.ink })
                .children(hit.then(|| serif("■ ", 28.0, 30.0)))
                .child(serif(m.used.to_string(), 28.0, 30.0))
                .child(serif("%", 14.0, 22.0))
        }))
}

/// Clicking the underlined "Working in" folder path.
pub type OnFolder = Rc<dyn Fn(&mut Window, &mut App)>;

/// Clicking an underlined file path under "Changed in this session".
pub type OnChangedFile = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// What the rail says about where the session works, besides the folder.
#[derive(Default)]
pub struct Work {
    /// The Branch block (drawn by the changes crate).
    pub branch: Option<AnyElement>,
    /// The block is the Working in block of several repositories: the folder line goes.
    pub replaces_folder: bool,
    /// "+ Add a repository" under the folder.
    pub add: Option<AnyElement>,
    /// "Change" beside the folder, opening the folder picker.
    pub change: Option<AnyElement>,
    /// Clicking the underlined folder path reveals it in the system file manager.
    pub on_folder: Option<OnFolder>,
    /// Clicking an underlined file under "Changed in this session" opens Changes on that file.
    pub on_changed_file: Option<OnChangedFile>,
}

/// The usage summary's sections, in order: the routing scene (`routing`, drawn by its own
/// view), the folder, the Branch block (`branch`, drawn by the changes crate), "This turn" (`turn`, likewise), the providers with `waffle`-px meters, the session's changes. The rail
/// puts them in its column, the sheet under its title.
pub fn usage_sections(model: &UsageSummary, waffle: f32, routing: Option<AnyElement>, work: Work, turn: Option<AnyElement>, t: &Waffle) -> Vec<AnyElement> {
    let mut sections: Vec<AnyElement> = Vec::with_capacity(4);
    sections.extend(routing);
    let Work { branch, replaces_folder, add, change, on_folder, on_changed_file } = work;
    sections.extend((!replaces_folder).then(|| {
        let folder_el: AnyElement = match on_folder {
            Some(on_folder) => div()
                .id("rail-folder-path")
                .min_w_0()
                .flex_1()
                .cursor_pointer()
                .hover(|s| s.opacity(0.75))
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    on_folder(window, cx);
                })
                .child(path(model.folder.clone(), t))
                .into_any_element(),
            None => path(model.folder.clone(), t).into_any_element(),
        };
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(caps("Working in", t))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_end()
                    .gap(px(8.0))
                    .child(folder_el)
                    .children(change),
            )
            .children(add)
            .into_any_element()
    }));
    sections.extend(branch);
    sections.extend(turn);
    sections.push(
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .mb(px(4.0))
                    .child(caps("Providers", t))
                    .child(div().text_size(px(12.0)).line_height(px(18.0)).text_color(t.muted).child(model.warning.clone())),
            )
            .children(model.providers.iter().map(|row| provider_row(row, waffle, t)))
            .into_any_element(),
    );
    if !model.changed.is_empty() {
        let hover = t.hover;
        sections.push(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(caps("Changed in this session", t))
                .children(model.changed.iter().enumerate().map(|(i, file)| {
                    let row = div()
                        .id(("rail-changed-file", i))
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .rounded(px(4.0))
                        .child(div().flex_1().min_w_0().child(path(file.path.clone(), t)))
                        .child(line_counts(file.added, file.removed, t));
                    match &on_changed_file {
                        Some(on_file) => {
                            let on_file = Rc::clone(on_file);
                            let name = file.path.clone();
                            row.cursor_pointer()
                                .hover(move |s| s.bg(hover))
                                .on_click(move |_, window, cx| {
                                    cx.stop_propagation();
                                    on_file(&name, window, cx);
                                })
                        }
                        None => row,
                    }
                }))
                .child(div().text_size(px(12.0)).line_height(px(18.0)).text_color(t.faint).child(model.tokens.clone()))
                .into_any_element(),
        );
    }
    sections
}

/// The compact usage sheet over the whole screen: a scrim, and from the bottom a paper sheet
/// (rounded top, at most 86 % of the window) with its grab bar, "Usage" and ×, then the usage
/// summary. A click on the scrim or × calls `close`.
pub fn usage_sheet(model: &UsageSummary, routing: Option<AnyElement>, work: Work, l: &ChatLayout, close: Close, t: &Waffle) -> Stateful<Div> {
    let on_scrim = Rc::clone(&close);
    let sheet = div()
        .id("usage-sheet")
        .occlude()
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .flex()
        .flex_col()
        .gap(px(20.0))
        .max_h(px(l.sheet_max_height()))
        .overflow_hidden()
        .pt(px(8.0))
        .px(px(20.0))
        .pb(px(24.0))
        .rounded_t(px(12.0))
        .bg(t.paper)
        .shadow(vec![BoxShadow { color: t.sheet, offset: gpui::point(px(0.0), px(-8.0)), blur_radius: px(32.0), spread_radius: px(0.0), inset: false }])
        // The grab bar may shrink (as in the design) when the summary fills the sheet.
        .child(div().flex_none().self_center().w(px(36.0)).h(px(4.0)).rounded(px(2.0)).bg(t.rule))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_between()
                .child(serif("Usage", 28.0, 30.0).text_color(t.ink))
                .child(
                    div()
                        .id("usage-sheet-close")
                        .size(px(32.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(6.0))
                        .cursor_pointer()
                        .text_size(px(18.0))
                        .text_color(t.muted)
                        .hover(|s| s.bg(t.hover).text_color(t.ink))
                        .on_click(move |_, window, cx| close(window, cx))
                        .child("×"),
                ),
        )
        .child(
            div()
                .id("usage-sheet-body")
                .flex()
                .flex_col()
                .gap(px(20.0))
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .children(usage_sections(model, l.sheet_waffle(), routing, work, None, t)),
        );
    let scrim = div()
        .id("usage-sheet-backdrop")
        .absolute()
        .inset_0()
        .on_click(move |_, window, cx| on_scrim(window, cx))
        .child(waffle::dialog::fading_scrim("usage-sheet", t));
    // The sheet rises from the bottom edge over a fading scrim (Motion: sheets on spring-heavy).
    div()
        .id("usage-sheet-scrim")
        .absolute()
        .inset_0()
        .flex()
        .flex_col()
        .justify_end()
        .child(scrim)
        .child(waffle::motion::Arrive::arrive_over(sheet, "usage-sheet-enter", waffle::motion::Enter::Sheet, l.sheet_max_height()))
}
