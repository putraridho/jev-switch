//! The details pane: this turn (model, why, how long, how far), plan use per provider, and the
//! context window. It folds by itself when the window is narrow.

use gpui::{div, prelude::*, px, Context, Div, FontWeight};
use turnout_core::infrastructure::engine::{now_ms, provider_name};

use crate::commands::tokens;
use crate::conversation::clock;
use crate::icon::{self, Icon};
use crate::theme::{Palette, Type};
use crate::ui::{pane_header, usage_bar, Button, Kind};
use crate::window::Workspace;

fn section(title: &str, t: Type) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(t.len(8.0))
        .px(t.len(12.0))
        .py(t.len(12.0))
        .border_t_1()
        .border_color(Palette::line())
        .child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .child(title.to_owned()),
        )
}

fn fact(label: &str, value: String, t: Type) -> Div {
    div()
        .flex()
        .gap(t.len(8.0))
        .text_size(t.small())
        .child(
            div()
                .flex_none()
                .w(t.len(70.0))
                .text_color(Palette::muted())
                .child(label.to_owned()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_color(Palette::text2())
                .child(value),
        )
}

/// "3 turns".
fn turns(n: u32) -> String {
    if n == 1 {
        "1 turn".into()
    } else {
        format!("{n} turns")
    }
}

/// "resets in 3h" for a time in ms since the epoch.
pub fn resets(at_ms: u64, now: u64) -> String {
    let mins = at_ms.saturating_sub(now) / 60_000;
    match mins {
        0 => "resets now".into(),
        1..=59 => format!("resets in {mins}m"),
        60..=2879 => format!("resets in {}h", mins / 60),
        _ => format!("resets in {}d", mins / 1440),
    }
}

impl Workspace {
    pub(crate) fn details_pane(&self, t: Type, cx: &mut Context<Self>) -> impl IntoElement {
        let now = now_ms();
        let mut pane = div()
            .id("details")
            .flex()
            .flex_col()
            .flex_none()
            .w(t.len(300.0))
            .h_full()
            .overflow_y_scroll()
            .bg(Palette::chrome())
            .border_l_1()
            .border_color(Palette::line())
            .child(pane_header("Details", None, t));

        if let Some(turn) = self.session.turns.last() {
            let mut s = section("This turn", t);
            if let Some(r) = &turn.route {
                s = s.child(fact(
                    "Model",
                    format!("{} · {}", provider_name(&r.provider), r.model),
                    t,
                ));
                if !r.reason.is_empty() {
                    s = s.child(fact("Why", r.reason.clone(), t));
                }
            }
            let took = turn
                .took_ms
                .unwrap_or_else(|| now.saturating_sub(turn.asked_ms));
            s = s.child(fact("Time", clock(took), t));
            let steps = match (turn.steps.len(), turn.failed_steps()) {
                (0, _) => "None".to_owned(),
                (n, 0) => n.to_string(),
                (n, f) => format!("{n}, {f} failed"),
            };
            s = s.child(fact("Steps", steps, t));
            if !self.session.workers.is_empty() {
                s = s.child(fact(
                    "Workers",
                    turnout_core::domain::team::summary(&self.session.workers),
                    t,
                ));
            }
            let files = turn.files();
            if !files.is_empty() {
                s = s.child(fact("Files", files.len().to_string(), t));
            }
            pane = pane.child(s);
        }

        if !self.plans.is_empty() {
            let mut s = section("Usage", t);
            for p in &self.plans {
                let id = p.provider.to_lowercase();
                s = s.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(t.len(6.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(t.len(8.0))
                                .child(icon::provider(&id, t.icon(), Palette::text2()))
                                .child(div().flex_1().child(p.provider.clone()))
                                .when_some(p.resets_ms, |d, at| {
                                    d.child(
                                        div()
                                            .text_size(t.small())
                                            .text_color(Palette::muted())
                                            .child(resets(at, now)),
                                    )
                                })
                                .child(
                                    div()
                                        .text_size(t.small())
                                        .text_color(if p.used >= 80 {
                                            Palette::needs()
                                        } else {
                                            Palette::text2()
                                        })
                                        .child(format!("{}%", p.used)),
                                ),
                        )
                        .child(usage_bar(p.used, t)),
                );
            }
            pane = pane.child(s);
        }

        if let Some((used, window)) = self.session.context {
            let pct = self.session.context_percent().unwrap_or(0);
            pane = pane.child(
                section("Context", t)
                    .child(fact(
                        "Used",
                        format!("{}k of {}k tokens", used / 1000, window / 1000),
                        t,
                    ))
                    .child(usage_bar(pct, t))
                    .child(
                        div().flex().child(
                        Button::new("compact", "Compact")
                            .icon(Icon::Layers)
                            .kind(Kind::Secondary)
                            .disabled(self.session.busy())
                            .render(t)
                            .tooltip(crate::tooltip::text(
                                "Summarizes the chat; your next message starts fresh from the summary",
                            ))
                            .on_click(cx.listener(|this, _, _, cx| this.compact(cx))),
                        ),
                    ),
            );
        }

        let spent = self.session.spent;
        if spent.turns > 0 {
            let mut s = section("Cost", t)
                .child(fact(
                    "Tokens",
                    format!("{} in · {} out", tokens(spent.input), tokens(spent.output)),
                    t,
                ))
                .child(fact(
                    "Time",
                    format!("{} over {}", clock(spent.ms), turns(spent.turns)),
                    t,
                ));
            if spent.unreported > 0 {
                s = s.child(fact(
                    "Missing",
                    format!("{} reported no counts", turns(spent.unreported)),
                    t,
                ));
            }
            pane = pane.child(s);
        }

        let ready: Vec<_> = self.providers.iter().filter(|p| !p.ready).collect();
        if !ready.is_empty() {
            let mut s = section("Not ready", t);
            for p in ready {
                s = s.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(t.len(8.0))
                        .text_size(t.small())
                        .child(Icon::Failed.view(t.icon(), Palette::muted()))
                        .child(div().flex_none().child(p.name.clone()))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_color(Palette::muted())
                                .child(p.detail.clone()),
                        ),
                );
            }
            pane = pane.child(s);
        }
        let _ = px(0.0);
        pane
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn reset_times_read_short() {
        assert_eq!(super::resets(0, 10), "resets now");
        assert_eq!(super::resets(30 * 60_000, 0), "resets in 30m");
        assert_eq!(super::resets(3 * 3_600_000, 0), "resets in 3h");
    }
}
