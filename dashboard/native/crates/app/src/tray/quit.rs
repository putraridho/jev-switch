//! "Quit Flashboard?" while a turn runs (Tray, close-to-tray and notifications · 4): the
//! words and the rule for when to ask are pure; the view is a small window of its own (the
//! main window may be closed to the tray), a Waffle dialog with focus on "Keep running".

use flashboard_agents::domain::agent::{Agent, AgentState, Origin};
use gpui::{div, prelude::*, App, Context, FocusHandle, Focusable, IntoElement, Render, SharedString, Window};
use waffle::button::Look;
use waffle::dialog::{action, overlay, raised_shadow};
use waffle::zoom::{px, Borders as _};
use waffle::focus::{FocusRing as _, Ring};
use waffle::{root_font, Mode, Waffle};

/// A turn Flashboard itself runs, which quitting would stop.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Turn {
    /// The provider answering ("Claude").
    pub provider: String,
    /// What it works on (the session's title).
    pub title: String,
}

/// The turns running in Flashboard: desktop agents that are working a step. A terminal
/// agent is `jev-code`'s own process and keeps going when Flashboard quits; one waiting on
/// the person is paused, not running.
pub fn running_turns(agents: &[&Agent]) -> Vec<Turn> {
    agents
        .iter()
        .filter(|agent| agent.origin == Origin::Desktop && agent.state == AgentState::Working)
        .map(|agent| Turn { provider: agent.provider.clone(), title: agent.title.clone() })
        .collect()
}

/// The question: its title, the sentence under it and the two buttons.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Prompt {
    /// "Quit Flashboard?"
    pub title: &'static str,
    /// What quitting does.
    pub body: String,
    /// The button that goes back.
    pub keep: &'static str,
    /// The button that quits.
    pub stop: &'static str,
}

/// What to ask before quitting while `turns` run; `None` when none do and quitting needs no
/// question.
pub fn prompt(turns: &[Turn]) -> Option<Prompt> {
    let body = match turns {
        [] => return None,
        [turn] => format!(
            "{} is still working on \u{201c}{}\u{201d}. Quitting stops the turn; the partial reply and any edits so far are kept.",
            turn.provider, turn.title
        ),
        many => format!("{} turns are still running. Quitting stops them; the partial replies and any edits so far are kept.", many.len()),
    };
    Some(Prompt { title: "Quit Flashboard?", body, keep: "Keep running", stop: "Stop and quit" })
}

/// The window's size.
pub const SIZE: (f32, f32) = (480.0, 240.0);

/// The confirm dialog as a view.
pub struct QuitConfirm {
    prompt: Prompt,
    mode: Option<Mode>,
    keep: FocusHandle,
    stop: FocusHandle,
}

impl QuitConfirm {
    /// A dialog asking `prompt`, focus on "Keep running".
    pub fn new(prompt: Prompt, mode: Option<Mode>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let keep = cx.focus_handle();
        window.focus(&keep, cx);
        Self { prompt, mode, keep, stop: cx.focus_handle() }
    }

    fn keep_running(window: &mut Window) {
        window.remove_window();
    }

    fn stop_and_quit(cx: &mut App) {
        cx.quit();
    }
}

impl Focusable for QuitConfirm {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.keep.clone()
    }
}

impl Render for QuitConfirm {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.mode, window);
        let keep = action("quit-keep", self.prompt.keep, Look::Default, false, &t)
            .track_focus(&self.keep)
            .focus_ring(Ring::on_paper(&t))
            .on_click(|_, window, _| Self::keep_running(window));
        let stop = action("quit-stop", self.prompt.stop, Look::Danger, false, &t)
            .track_focus(&self.stop)
            .focus_ring(Ring::on_paper(&t))
            .on_click(|_, _, cx| Self::stop_and_quit(cx));
        // CoverageSheets "4 · Quit while a turn runs": 400 wide, a sans title, buttons 32 high.
        let card = div()
            .id("quit-card")
            .flex()
            .flex_col()
            .gap(px(12.0))
            .w(px(400.0))
            .max_w_full()
            .px(px(20.0))
            .py(px(18.0))
            .rounded(px(8.0))
            .bg(t.paper)
            .border_w(1.0)
            .border_color(t.rule)
            .shadow(raised_shadow())
            .child(div().text_size(px(16.0)).line_height(px(24.0)).font_weight(gpui::FontWeight::SEMIBOLD).child(SharedString::from(self.prompt.title)))
            .child(div().text_size(px(14.0)).line_height(px(22.0)).text_color(t.muted).child(SharedString::from(self.prompt.body.clone())))
            .child(div().flex().gap(px(8.0)).justify_end().child(keep.px(px(12.0))).child(stop.px(px(12.0))));
        let card = div().size_full().flex().items_center().justify_center().child(card);
        let (keep_focus, stop_focus) = (self.keep.clone(), self.stop.clone());
        div()
            .id("quit-confirm")
            .relative()
            .size_full()
            .bg(t.paper)
            .text_color(t.ink)
            .font(root_font())
            .text_size(gpui::px(14.0))
            .map(waffle::focus::tab_navigation)
            .on_key_down(move |event, window, cx| match event.keystroke.key.as_str() {
                "escape" => Self::keep_running(window),
                "enter" | "space" if stop_focus.is_focused(window) => Self::stop_and_quit(cx),
                "enter" | "space" if keep_focus.is_focused(window) => Self::keep_running(window),
                _ => {}
            })
            .child(overlay("quit", card, None, 10, &t))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flashboard_agents::domain::agent::AgentId;

    fn agent(id: u32, origin: Origin, state: AgentState) -> Agent {
        Agent {
            id: AgentId(id),
            title: "Dark-mode toggle in Settings".into(),
            provider: "Claude".into(),
            model: String::new(),
            repo: String::new(),
            origin,
            here: false,
            state,
            elapsed_secs: 0,
            waiting_secs: 0,
            step_count: 0,
            recent: Vec::new(),
            summary: String::new(),
            turn: Vec::new(),
        }
    }

    #[test]
    fn only_desktop_turns_that_work_count() {
        let working = agent(1, Origin::Desktop, AgentState::Working);
        let terminal = agent(2, Origin::Terminal, AgentState::Working);
        let stopped = agent(3, Origin::Desktop, AgentState::Stopped { reason: "done".into() });
        let turns = running_turns(&[&working, &terminal, &stopped]);
        assert_eq!(turns, vec![Turn { provider: "Claude".into(), title: "Dark-mode toggle in Settings".into() }]);
        assert_eq!(prompt(&running_turns(&[&terminal, &stopped])), None);
    }

    #[test]
    fn the_question_names_the_turn() {
        let one = prompt(&[Turn { provider: "Claude".into(), title: "Dark-mode toggle in Settings".into() }]).expect("one turn runs");
        assert_eq!(one.title, "Quit Flashboard?");
        assert_eq!(
            one.body,
            "Claude is still working on \u{201c}Dark-mode toggle in Settings\u{201d}. Quitting stops the turn; the partial reply and any edits so far are kept."
        );
        assert_eq!((one.keep, one.stop), ("Keep running", "Stop and quit"));
        let turn = Turn { provider: "Codex".into(), title: "x".into() };
        let two = prompt(&[turn.clone(), turn]).expect("two turns run");
        assert!(two.body.starts_with("2 turns are still running."));
    }
}
