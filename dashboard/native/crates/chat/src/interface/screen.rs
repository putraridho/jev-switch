//! The Chat screen: composes the conversation, composer, sessions and routing scene.
//!
//! [`ChatScreen`] owns the ports and the derived models; it maps the domain onto each
//! component's own view model (the conversation's, the composer's, the sessions list's, the
//! approval card's, the usage summary's) once per change, and lays them out per
//! `ChatFluid.tsx`: a compact top bar under 520, the sessions column (or icons, or a drawer),
//! the reading column with its head, turns and composer, and the usage rail (or strip, or
//! sheet). The window's header and nav are the shell's.

use std::rc::Rc;
use std::sync::Arc;

use flashboard_usage::domain::waffle::{Waffle as Meter, SIDE};
use flashboard_usage::interface::meter::waffle as waffle_meter;
use gpui::{
    div, prelude::*, px, AnyElement, App, Context, Div, Entity, FocusHandle, Focusable, FontWeight, KeyDownEvent, ListAlignment, ListState,
    SharedString, Window, WindowId,
};
use jev_usage_core::ipc::ProviderKey;
use waffle::text::serif;
use waffle::{Mode, Waffle};

use super::approval::{approval_card, Answer, ApprovalCard, Request};
use super::composer::{Composer, ComposerEvent, ComposerModel};
use super::conversation::{self, ConversationModel, Row};
use super::sessions::{Chrome, SessionsEvent, SessionsPanel};
use super::split::{usage_sections, usage_sheet, ChangedFile, PanelSplit, UsageRow, UsageSummary};
use crate::application::ports::{ChatPorts, Decision, Mode as TurnMode};
use crate::domain::composer::Activity;
use crate::domain::layout::{ChatLayout, PanelSizes, Rail, Sessions, Viewport};
use crate::domain::room::{self, Footprint, ProviderRoom};
use crate::domain::sessions::drawer_width;
use crate::domain::transcript::{Reply, Transcript};

/// The column width under which steps shorten ("ran 1", no command time, no route reason).
const NARROW_UNDER: f32 = 400.0;

/// The level at which a meter turns critical, as Usage draws it.
const CRITICAL_AT: u8 = 95;

/// What is open over the screen.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Overlay {
    /// The sessions drawer (compact, medium).
    Sessions,
    /// The usage sheet (compact) or the rail over the conversation (medium).
    Usage,
}

/// The conversation model and what it was built for.
struct Built {
    transcript: Arc<Transcript>,
    narrow: bool,
    model: Rc<ConversationModel>,
    rows: Rc<[Row]>,
}

/// The parts that live in a window (their text fields subscribe through it): made on the
/// first frame in a window and again in the next window, the draft carried over.
struct Parts {
    window: WindowId,
    composer: Entity<Composer>,
    sessions: Entity<SessionsPanel>,
}

/// The Chat screen.
pub struct ChatScreen {
    ports: ChatPorts,
    transcript: Arc<Transcript>,
    providers: Vec<ProviderRoom>,
    warn_at: u8,
    footprint: Footprint,
    built: Option<Built>,
    list: ListState,
    summary: Rc<UsageSummary>,
    parts: Option<Parts>,
    split: PanelSplit,
    overlay: Option<Overlay>,
    turn_mode: TurnMode,
    h24: bool,
    mode: Option<Mode>,
    focus: FocusHandle,
}

impl ChatScreen {
    /// The screen over `ports`, in `mode` (else the system's). It is made once and kept
    /// across windows.
    pub fn new(ports: ChatPorts, mode: Option<Mode>, cx: &mut Context<Self>) -> Self {
        let t = Waffle::new(mode.unwrap_or(Mode::Light));
        let transcript = ports.feed.transcript();
        let providers = ports.room.providers();
        let warn_at = ports.room.warn_at();
        let footprint = ports.room.footprint();
        let split = PanelSplit::new(PanelSizes::default(), t, cx, |screen: &mut Self| &mut screen.split);
        Self::watch(&ports, cx);
        let mut screen = Self {
            ports,
            transcript,
            providers,
            warn_at,
            footprint,
            built: None,
            list: ListState::new(0, ListAlignment::Bottom, px(800.0)).measure_all(),
            summary: Rc::new(UsageSummary {
                folder: SharedString::default(),
                warning: SharedString::default(),
                providers: Vec::new(),
                changed: Vec::new(),
                tokens: SharedString::default(),
            }),
            parts: None,
            split,
            overlay: None,
            turn_mode: TurnMode::default(),
            h24: false,
            mode,
            focus: cx.focus_handle(),
        };
        screen.summary = Rc::new(screen.usage_summary());
        screen
    }

    /// The composer and the sessions list for `window`, made when it is a new one.
    fn parts(&mut self, window: &mut Window, cx: &mut Context<Self>) -> (Entity<Composer>, Entity<SessionsPanel>) {
        let id = window.window_handle().window_id();
        if let Some(parts) = self.parts.as_ref().filter(|parts| parts.window == id) {
            return (parts.composer.clone(), parts.sessions.clone());
        }
        let draft = self.parts.as_ref().map(|parts| parts.composer.read(cx).draft(cx).to_owned());
        let mode = self.mode;
        let composer = cx.new(|cx| Composer::new(ComposerModel::default(), mode, window, cx));
        if let Some(draft) = draft.filter(|d| !d.is_empty()) {
            composer.update(cx, |composer, cx| composer.set_draft(&draft, window, cx));
        }
        cx.subscribe_in(&composer, window, Self::on_composer).detach();
        let (list, today) = (self.ports.sessions.list(), self.ports.sessions.today());
        let chrome = Chrome::Column { width: 0.0, short: false };
        let sessions = cx.new(|cx| SessionsPanel::new(list, today, chrome, mode, window, cx));
        let open = self.transcript.head().id;
        sessions.update(cx, |panel, cx| panel.open(open, cx));
        cx.subscribe_in(&sessions, window, Self::on_sessions).detach();
        self.parts = Some(Parts { window: id, composer: composer.clone(), sessions: sessions.clone() });
        (composer, sessions)
    }

    /// Follows the feed and the sessions list: each change swaps in the new state and redraws.
    fn watch(ports: &ChatPorts, cx: &mut Context<Self>) {
        let changes = ports.feed.changed();
        cx.spawn(async move |this, cx| {
            let mut next = changes;
            while next.await {
                let Ok(fresh) = this.update(cx, |screen, cx| {
                    screen.refresh(cx);
                    screen.ports.feed.changed()
                }) else {
                    break;
                };
                next = fresh;
            }
        })
        .detach();
        let listed = ports.sessions.changed();
        cx.spawn(async move |this, cx| {
            let mut next = listed;
            while next.await {
                let Ok(fresh) = this.update(cx, |screen, cx| {
                    let (list, today) = (screen.ports.sessions.list(), screen.ports.sessions.today());
                    if let Some(parts) = &screen.parts {
                        parts.sessions.update(cx, |panel, cx| panel.set_sessions(list, today, cx));
                    }
                    screen.ports.sessions.changed()
                }) else {
                    break;
                };
                next = fresh;
            }
        })
        .detach();
    }

    /// Reads the feed again (after a change, or an action on the samples).
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.transcript = self.ports.feed.transcript();
        self.providers = self.ports.room.providers();
        self.footprint = self.ports.room.footprint();
        self.summary = Rc::new(self.usage_summary());
        cx.notify();
    }

    /// The open session's transcript.
    pub fn transcript(&self) -> &Transcript {
        &self.transcript
    }

    /// Opens `overlay` (or closes it with `None`).
    pub fn show(&mut self, overlay: Option<Overlay>, cx: &mut Context<Self>) {
        self.overlay = overlay;
        cx.notify();
    }

    fn on_composer(&mut self, _: &Entity<Composer>, event: &ComposerEvent, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.transcript.head().id;
        match event {
            ComposerEvent::Send(draft) => {
                let answer = self.ports.send.send(session, draft.clone());
                let text = draft.text.clone();
                cx.spawn_in(window, async move |this, cx| {
                    let sent = answer.await.is_ok();
                    let _ = this.update_in(cx, |screen, window, cx| {
                        if !sent {
                            // Nothing changed: the message goes back into the box.
                            if let Some(parts) = &screen.parts {
                                parts.composer.update(cx, |composer, cx| composer.set_draft(&text, window, cx));
                            }
                        }
                        screen.refresh(cx);
                    });
                })
                .detach();
            }
            ComposerEvent::Stop => {
                self.ports.stop.stop(session);
                self.refresh(cx);
            }
            ComposerEvent::Mode(mode) => self.turn_mode = *mode,
            ComposerEvent::Attach | ComposerEvent::PickModel | ComposerEvent::Orchestrate(_) | ComposerEvent::More | ComposerEvent::Changed => {}
        }
    }

    fn on_sessions(&mut self, _: &Entity<SessionsPanel>, event: &SessionsEvent, _: &mut Window, cx: &mut Context<Self>) {
        match *event {
            SessionsEvent::Open(id) => {
                self.ports.sessions.open(id);
                self.overlay = None;
                self.refresh(cx);
            }
            SessionsEvent::New => {
                self.ports.sessions.create();
                self.overlay = None;
                self.refresh(cx);
            }
            SessionsEvent::Close => self.show(None, cx),
            SessionsEvent::Action(..) | SessionsEvent::ShowArchived => {}
        }
    }

    fn decide(&mut self, answer: Answer, _: &mut Window, cx: &mut Context<Self>) {
        let decision = match answer {
            Answer::AllowOnce => Decision::AllowOnce,
            Answer::AllowAlways => Decision::AlwaysAllow,
            Answer::Deny => Decision::Deny,
        };
        self.ports.approve.decide(self.transcript.head().id, decision);
        self.refresh(cx);
    }

    // ---------- the domain, mapped onto each component's model ----------

    /// The conversation's model for a column that is `narrow` or not, rebuilt only when the
    /// transcript or the width class changed.
    fn conversation_model(&mut self, narrow: bool) -> (Rc<ConversationModel>, Rc<[Row]>) {
        if let Some(built) = &self.built {
            if Arc::ptr_eq(&built.transcript, &self.transcript) && built.narrow == narrow {
                return (Rc::clone(&built.model), Rc::clone(&built.rows));
            }
        }
        let ready = room::ready(&self.providers);
        let model = Rc::new(ConversationModel::build(&self.transcript, narrow, self.h24, &ready));
        let rows: Rc<[Row]> = model.rows().into();
        // Every row may have changed: the list measures them again, still held to the bottom.
        self.list.reset(rows.len());
        self.built = Some(Built { transcript: Arc::clone(&self.transcript), narrow, model: Rc::clone(&model), rows: Rc::clone(&rows) });
        (model, rows)
    }

    /// The provider answering the live turn, as Usage keys it.
    fn busy_key(&self) -> Option<ProviderKey> {
        let name = self.transcript.busy_provider()?;
        ProviderKey::ALL.into_iter().find(|key| jev_usage_core::text::provider_name(*key).eq_ignore_ascii_case(name))
    }

    fn composer_model(&self, layout: &ChatLayout) -> ComposerModel {
        let activity = match self.busy_key() {
            Some(key) => Activity::Working(key),
            None => Activity::Ready,
        };
        ComposerModel {
            activity,
            mode: self.turn_mode,
            toolbar: layout.toolbar,
            short: layout.short,
            body: layout.body,
            ..ComposerModel::default()
        }
    }

    fn approval(&self) -> Option<ApprovalCard> {
        let reply = self.transcript.live()?.reply.as_ref()?;
        let command = reply.waiting_command()?;
        Some(ApprovalCard {
            provider: reply.provider.to_string().into(),
            request: Request::Command { command: command.line.to_string().into(), destructive: None },
            mode: format!("{} mode", self.turn_mode.label()).into(),
            always: command.always_rule().map(Into::into),
            outside: None,
            explain_focus: false,
            shown: std::time::Instant::now(),
        })
    }

    fn meter(&self, used: u8) -> Meter {
        Meter { used, raised: used >= self.warn_at, stale: false, pending: false, warn_at: self.warn_at, critical_at: CRITICAL_AT }
    }

    fn usage_summary(&self) -> UsageSummary {
        let busy = self.transcript.busy_provider();
        UsageSummary {
            folder: self.transcript.head().folder.to_string().into(),
            warning: format!("▸ {}% warning mark", self.warn_at).into(),
            providers: self
                .providers
                .iter()
                .map(|p| UsageRow {
                    name: p.name.to_string().into(),
                    line: p.line.to_string().into(),
                    meter: p.used.map(|used| self.meter(used)),
                    answering: busy.is_some_and(|b| *b == p.name),
                })
                .collect(),
            changed: self
                .footprint
                .changes
                .iter()
                .map(|c| ChangedFile { path: c.path.to_string().into(), added: c.added, removed: c.removed })
                .collect(),
            tokens: self.footprint.tokens_line().into(),
        }
    }

    /// The provider the usage button's mini waffle shows: the one answering this session.
    fn session_meter(&self) -> Option<Meter> {
        let last = self.transcript.turns().last().and_then(|turn| turn.reply.as_ref()).map(|r: &Reply| &r.provider);
        let provider = last.and_then(|name| self.providers.iter().find(|p| p.name == *name)).or_else(|| self.providers.iter().find(|p| p.ready()))?;
        provider.used.map(|used| self.meter(used))
    }

    // ---------- drawing ----------

    /// A Waffle meter `size` px square.
    fn mini_waffle(meter: Meter, size: f32, t: &Waffle) -> Div {
        div().size(px(size)).flex_none().overflow_hidden().child(waffle_meter(meter, size / SIDE as f32, false, t))
    }

    /// The sessions glyph: a 14 × 12 window with a rule 3 px in.
    fn sessions_glyph(t: &Waffle) -> Div {
        div().relative().flex_none().w(px(14.0)).h(px(12.0)).border(px(1.5)).border_color(t.ink).rounded(px(2.0))
            .child(div().absolute().left(px(1.5)).top_0().bottom_0().w(px(1.5)).bg(t.ink))
    }

    /// A 36 px square button with a rule border.
    fn icon_box(id: &'static str, child: impl IntoElement, t: &Waffle) -> gpui::Stateful<Div> {
        div().id(id).flex().flex_none().items_center().justify_center().size(px(36.0)).border_1().border_color(t.rule).rounded(px(6.0)).cursor_pointer().child(child)
    }

    fn sessions_button(&self, t: &Waffle, cx: &mut Context<Self>) -> impl IntoElement {
        Self::icon_box("chat-sessions", Self::sessions_glyph(t), t)
            .on_click(cx.listener(|screen, _, _, cx| screen.show(Some(Overlay::Sessions), cx)))
    }

    /// The compact top bar: Sessions, the title on one line, Usage; as tall as the header.
    fn top_bar(&self, layout: &ChatLayout, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let usage = Self::icon_box("chat-usage", div().children(self.session_meter().map(|m| Self::mini_waffle(m, 16.0, t))), t)
            .on_click(cx.listener(|screen, _, _, cx| screen.show(Some(Overlay::Usage), cx)));
        div().flex().flex_none().items_center().gap(px(12.0)).h(px(layout.header)).px(px(12.0)).border_b_1().border_color(t.rule)
            .child(self.sessions_button(t, cx))
            .child(div().flex_1().min_w_0().text_center().text_size(px(14.0)).line_height(px(20.0)).font_weight(FontWeight::SEMIBOLD).truncate().child(SharedString::from(self.transcript.title().to_owned())))
            .child(usage)
    }

    /// The head over the turns: the title in serif (two lines at most), then "Started … · n
    /// turns" at wide and up; at medium the Sessions button before it.
    fn head(&self, layout: &ChatLayout, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let meta = (!layout.short && layout.class >= waffle::fluid::Class::Wide).then(|| self.transcript.meta(self.h24)).flatten();
        let size = layout.title;
        div().flex().flex_none().items_center().gap(px(12.0)).when(layout.short, |h| h.pb(px(8.0)))
            .when(layout.class == waffle::fluid::Class::Medium, |h| h.child(self.sessions_button(t, cx)))
            .child(
                div().flex().flex_col().flex_1().min_w_0().gap(px(4.0))
                    .child(serif(SharedString::from(self.transcript.title().to_owned()), size, (size * 1.1).round()).line_clamp(2))
                    .children(meta.map(|meta| div().text_size(px(12.0)).line_height(px(16.0)).text_color(t.muted).child(meta))),
            )
    }

    /// What sits at the bottom of the column: the agent's suggested replies, then the approval
    /// card while a command waits, else the composer.
    fn bottom(&self, composer: &Entity<Composer>, layout: &ChatLayout, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let suggestions = self.transcript.suggestions().iter().enumerate().map(|(i, s)| {
            div().id(("chat-suggestion", i)).flex().flex_none().self_start().items_center().h(px(28.0)).px(px(12.0)).rounded(px(14.0)).border_1().border_color(t.rule).text_size(px(13.0)).text_color(t.muted).cursor_pointer().child(SharedString::from(s.to_string()))
        });
        let action: AnyElement = match self.approval() {
            Some(card) => {
                let on_answer: super::approval::OnAnswer<Self> = Rc::new(|screen, answer, window, cx| screen.decide(answer, window, cx));
                approval_card(&card, layout.compact(), None, on_answer, t, cx).into_any_element()
            }
            None => composer.clone().into_any_element(),
        };
        div().flex().flex_col().flex_none().gap(px(10.0)).when(layout.compact(), |b| b.px(px(12.0)).pb(px(12.0))).children(suggestions).child(action)
    }

    /// The conversation: head, turns and bottom in the reading column, centred.
    fn conversation(&mut self, composer: &Entity<Composer>, layout: &ChatLayout, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let (model, rows) = self.conversation_model(layout.measure < NARROW_UNDER);
        let turns = conversation::turns(&model, &rows, &self.list, layout, t);
        let empty = self.transcript.is_empty();
        if layout.compact() {
            return div().flex().flex_col().flex_1().min_h_0().w_full().child(turns).child(self.bottom(composer, layout, t, cx));
        }
        let (top, bottom) = match (layout.short, layout.class) {
            (true, _) => (12.0, 8.0),
            (false, waffle::fluid::Class::Medium) => (20.0, 16.0),
            _ => (28.0, 16.0),
        };
        div().flex().flex_col().items_center().flex_1().min_h_0().w_full().pt(px(top)).pb(px(bottom)).px(px(layout.pad)).child(
            div().flex().flex_col().flex_1().min_h_0().w_full().max_w(px(crate::domain::layout::READING_MAX))
                .when(!empty, |c| c.child(self.head(layout, t, cx)))
                .child(turns.mt(px(12.0)))
                .child(self.bottom(composer, layout, t, cx)),
        )
    }

    /// The wide icon column: Sessions, New, Search.
    fn icon_column(&self, layout: &ChatLayout, t: &Waffle, cx: &mut Context<Self>) -> Div {
        let slot = |id: &'static str| div().id(id).flex().items_center().justify_center().size(px(32.0)).rounded(px(6.0)).cursor_pointer();
        div().flex().flex_col().items_center().gap(px(8.0)).pt(px(if layout.short { 10.0 } else { 20.0 }))
            .child(slot("chat-icon-sessions").child(Self::sessions_glyph(t)).on_click(cx.listener(|screen, _, _, cx| screen.show(Some(Overlay::Sessions), cx))))
            .child(
                slot("chat-icon-new").border_1().border_color(t.faint).text_size(px(20.0)).font_weight(FontWeight::LIGHT).child("+")
                    .on_click(cx.listener(|screen, _, _, cx| {
                        screen.ports.sessions.create();
                        screen.refresh(cx);
                    })),
            )
            .child(slot("chat-icon-search").child(search_glyph(t)).on_click(cx.listener(|screen, _, _, cx| screen.show(Some(Overlay::Sessions), cx))))
    }

    /// The rail's column: padding 28 24 (14 short), its sections 28 apart (16 short).
    fn rail(&self, layout: &ChatLayout, t: &Waffle) -> Div {
        let short = layout.short;
        div().flex().flex_col().size_full().overflow_hidden().py(px(if short { 14.0 } else { 28.0 })).px(px(24.0)).gap(px(if short { 16.0 } else { 28.0 }))
            .children(usage_sections(&self.summary, layout.rail_waffle(), Some(routing_placeholder(short, t)), t))
    }

    /// The medium strip: the first three providers' mini waffles with their share and name;
    /// pressing it opens the rail over the conversation.
    fn strip(&self, layout: &ChatLayout, t: &Waffle, cx: &mut Context<Self>) -> impl IntoElement {
        let shown: Vec<&ProviderRoom> = self.providers.iter().filter(|p| p.used.is_some()).take(3).collect();
        let more = self.providers.len().saturating_sub(shown.len());
        let short = layout.short;
        div().id("chat-strip").flex().flex_col().items_center().size_full().overflow_hidden().gap(px(if short { 10.0 } else { 16.0 })).pt(px(if short { 12.0 } else { 20.0 })).cursor_pointer()
            .on_click(cx.listener(|screen, _, _, cx| screen.show(Some(Overlay::Usage), cx)))
            .children(shown.into_iter().map(|p| {
                let used = p.used.unwrap_or(0);
                div().flex().flex_col().items_center().gap(px(3.0))
                    .child(Self::mini_waffle(self.meter(used), 32.0, t))
                    .child(div().text_size(px(11.0)).line_height(px(14.0)).font_weight(FontWeight::SEMIBOLD).child(format!("{used}%")))
                    .when(!short, |c| c.child(div().text_size(px(10.0)).line_height(px(13.0)).text_color(t.muted).child(room::strip_name(&p.name))))
            }))
            .when(more > 0, |s| s.child(div().text_size(px(10.0)).line_height(px(13.0)).text_color(t.faint).child(format!("+{more}"))))
    }

    /// What is open over the screen, if anything.
    fn overlay(&self, sessions: &Entity<SessionsPanel>, layout: &ChatLayout, t: &Waffle, cx: &mut Context<Self>) -> Option<AnyElement> {
        let close: super::split::Close = {
            let this = cx.entity().downgrade();
            Rc::new(move |_, cx: &mut App| {
                let _ = this.update(cx, |screen, cx| screen.show(None, cx));
            })
        };
        match self.overlay? {
            Overlay::Sessions => Some(sessions.clone().into_any_element()),
            Overlay::Usage if layout.compact() => Some(usage_sheet(&self.summary, Some(routing_placeholder(true, t)), layout, close, t).into_any_element()),
            Overlay::Usage => {
                let body = div().flex().flex_col().gap(px(28.0)).children(usage_sections(&self.summary, layout.rail_waffle(), Some(routing_placeholder(layout.short, t)), t));
                let sheet = super::notices::overlay_sheet("Usage", crate::domain::layout::rail_default(layout.width).max(320.0), body, t);
                Some(div().id("chat-rail-overlay").absolute().inset_0().child(sheet).on_click(move |_, window, cx| close(window, cx)).into_any_element())
            }
        }
    }
}

/// The search glyph: a 9 px ring and its handle.
fn search_glyph(t: &Waffle) -> Div {
    div().relative().flex_none().size(px(14.0))
        .child(div().absolute().left_0().top_0().size(px(9.0)).border(px(1.5)).border_color(t.ink).rounded(px(6.0)))
        .child(div().absolute().left(px(8.0)).top(px(10.0)).w(px(5.0)).h(px(1.5)).bg(t.ink))
}

/// Where the routing scene goes until its view lands: its label row, the 250 px scene box
/// (150 short) and its counts line, at the scene's sizes, so the rail lays out as designed.
fn routing_placeholder(short: bool, t: &Waffle) -> AnyElement {
    div().flex().flex_col().gap(px(8.0))
        .child(
            div().flex().justify_between().items_baseline()
                .child(waffle::text::tracked("Routing", 12.0, 0.6, t.muted).line_height(px(16.0)))
                .child(div().text_size(px(11.0)).text_color(t.muted).child("Drag to turn")),
        )
        .child(div().h(px(if short { 150.0 } else { 250.0 })).mx(px(-8.0)).bg(t.desk).border_1().border_color(t.rule).rounded(px(10.0)))
        .child(div().h(px(16.0)))
        .into_any_element()
}

impl Focusable for ChatScreen {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ChatScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.mode, window);
        let size = window.viewport_size();
        let layout = self.split.layout(Viewport::new(f32::from(size.width), f32::from(size.height)));
        // Each component hears about a change of its own model only.
        let (composer, sessions) = self.parts(window, cx);
        let model = self.composer_model(&layout);
        if *composer.read(cx).model() != model {
            composer.update(cx, |c, cx| c.set_model(model, cx));
        }
        let chrome = match (layout.sessions, self.overlay) {
            (Sessions::Column(width), _) => Chrome::Column { width, short: layout.short },
            _ => Chrome::Drawer { width: drawer_width(layout.width, layout.compact()) },
        };
        sessions.update(cx, |panel, cx| panel.set_chrome(chrome, cx));

        let conversation = self.conversation(&composer, &layout, &t, cx).into_any_element();
        let overlay = self.overlay(&sessions, &layout, &t, cx);
        let sessions = match layout.sessions {
            Sessions::Column(_) => Some(sessions.into_any_element()),
            Sessions::Icons => Some(self.icon_column(&layout, &t, cx).into_any_element()),
            Sessions::Drawer(_) => None,
        };
        let rail = match layout.rail {
            Rail::Column(_) => Some(self.rail(&layout, &t).into_any_element()),
            Rail::Strip => Some(self.strip(&layout, &t, cx).into_any_element()),
            Rail::Folded | Rail::Sheet => None,
        };
        let row = self.split.row(&layout, sessions, conversation, rail, &t, cx);
        div()
            .key_context("Chat")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|screen, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" && screen.overlay.is_some() {
                    screen.show(None, cx);
                    cx.stop_propagation();
                }
            }))
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .bg(t.paper)
            .text_color(t.ink)
            .when(layout.compact(), |s| s.child(self.top_bar(&layout, &t, cx)))
            .child(row)
            .children(overlay)
    }
}
