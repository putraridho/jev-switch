//! The pieces every Settings page is made of: the paper panel, the row, the dashed reset
//! zone, the dot glyph, the status mark and the "Saved" tag.

use gpui::{div, prelude::*, AnyElement, Div, FontWeight, Hsla, SharedString};
use waffle::zoom::Borders;
use waffle::px;
use waffle::button::{button, Look};
use waffle::theme::face;
use waffle::Waffle;

use crate::domain::folder::CHANGE;
use crate::domain::layout::Layout;
use crate::domain::page::Glyph;
use crate::domain::status::{Health, Tone};

/// The line height the design's pages inherit (1.5 em): what a line is tall where the design
/// sets none.
pub const NORMAL_LINE: f32 = 1.5;

/// The colour of a status tone.
pub fn tone(tone: Tone, t: &Waffle) -> Hsla {
    match tone {
        Tone::Added => t.added,
        Tone::Stale => t.stale,
        Tone::Alert => t.alert,
        Tone::Muted => t.muted,
        Tone::Faint => t.faint,
    }
}

/// The login mark ◌ drawn as a ring of eight dots: the design's glyph is a small dotted
/// circle that the bundled faces do not have.
const RING: f32 = 9.0;

/// A status glyph in `color`: bold text, and for ◌ (needs you) the dotted ring.
pub fn status_glyph(glyph: &'static str, color: Hsla) -> Div {
    if glyph != "◌" {
        return div().flex_none().font_weight(FontWeight::BOLD).text_color(color).child(glyph);
    }
    let dot = 1.5;
    let radius = (RING - dot) / 2.0;
    let dots = (0..8).map(move |k| {
        let angle = k as f32 * std::f32::consts::FRAC_PI_4;
        div().absolute().size(px(dot)).rounded_full().bg(color).left(px(radius + radius * angle.cos())).top(px(radius + radius * angle.sin()))
    });
    div().relative().flex_none().size(px(RING)).self_center().children(dots)
}

/// A status: its bold glyph, then the words, in its tone.
pub fn status(health: Health, text: impl Into<SharedString>, t: &Waffle) -> Div {
    div()
        .flex()
        .gap(px(5.0))
        .min_w_0()
        .text_size(px(13.0))
        .text_color(tone(health.tone(), t))
        .child(status_glyph(health.glyph(), tone(health.tone(), t)))
        .child(div().min_w_0().truncate().child(text.into()))
}

/// A page's 5 × 5 dot glyph, `size` square: full dots in `color`, the rest small and faint.
pub fn glyph(glyph: Glyph, size: f32, color: Hsla, t: &Waffle) -> Div {
    let pitch = size / 5.0;
    let mut grid = div().flex().flex_col().flex_none().size(px(size));
    for y in 0..5 {
        let mut row = div().flex().h(px(pitch));
        for x in 0..5 {
            let full = glyph.full(x, y);
            let d = if full { pitch * 0.76 } else { pitch * 0.32 };
            let dot = div().size(px(d)).rounded(px(d / 2.0)).bg(if full { color } else { t.faint.opacity(0.55) });
            row = row.child(div().flex().items_center().justify_center().size(px(pitch)).child(dot));
        }
        grid = grid.child(row);
    }
    grid
}

/// The Workspace group's scope: its folder in mono, then "Change" (12 px in the nav and the
/// index, 13 px under a page's title). "Change" runs `on_change` (Chat's folder picker).
pub fn scope_line(id: &'static str, folder: &str, small: bool, t: &Waffle, on_change: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static) -> Div {
    let size = if small { 12.0 } else { 13.0 };
    let change = div().id(id).flex_none().underline().cursor_pointer().hover(|s| s.text_color(t.muted)).on_click(on_change).child(CHANGE);
    div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .min_w_0()
        .text_size(px(size))
        .text_color(t.ink)
        .child(div().min_w_0().truncate().font_family(face::MONO).child(SharedString::from(folder.to_owned())))
        .child(change)
}

/// "✓ Saved", in the added green.
pub fn saved(t: &Waffle) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(5.0))
        .px(px(4.0))
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(t.added)
        .child(div().font_weight(FontWeight::BOLD).child("✓"))
        .child("Saved")
}

/// A panel's head: its title, the line under it, and what sits on the right.
#[derive(Default)]
pub struct Head {
    /// "Shown on Usage".
    pub title: Option<SharedString>,
    /// The line under it.
    pub purpose: Option<SharedString>,
    /// A button on the right.
    pub right: Option<AnyElement>,
    /// A glyph before the title.
    pub mark: Option<AnyElement>,
}

impl Head {
    /// A head with a title.
    pub fn titled(title: impl Into<SharedString>) -> Self {
        Self { title: Some(title.into()), ..Self::default() }
    }

    /// With the line under the title.
    pub fn purpose(mut self, purpose: impl Into<SharedString>) -> Self {
        self.purpose = Some(purpose.into());
        self
    }

    /// With a glyph before the title.
    pub fn mark(mut self, mark: impl IntoElement) -> Self {
        self.mark = Some(mark.into_any_element());
        self
    }

    /// With something on the right.
    pub fn right(mut self, right: impl IntoElement) -> Self {
        self.right = Some(right.into_any_element());
        self
    }
}

/// A paper panel: 1 px rule, r 10, no shadow; the head, then `body` inside the side padding.
pub fn panel(head: Head, body: Div, l: &Layout, t: &Waffle) -> Div {
    let x = l.panel_pad();
    let titled = head.title.is_some() || head.right.is_some();
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .bg(t.paper)
        .border_w(1.0)
        .border_color(t.rule)
        .rounded(px(10.0))
        .when(titled, |p| {
            p.child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(12.0))
                    .pt(px(if l.compact() { 14.0 } else { 16.0 }))
                    .pb(px(4.0))
                    .px(px(x))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.0))
                            .children(head.title.map(|title| {
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .text_size(px(15.0))
                                    .line_height(px(22.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .children(head.mark)
                                    .child(title)
                            }))
                            .children(head.purpose.map(|purpose| {
                                div().text_size(px(13.0)).line_height(px(20.0)).text_color(t.muted).child(purpose)
                            })),
                    )
                    .children(head.right),
            )
        })
        .child(body.px(px(x)))
}

/// A row in a panel: the label, its help and meta lines on the left, the control on the right.
pub struct Row {
    label: AnyElement,
    help: Option<AnyElement>,
    meta: Option<AnyElement>,
    control: Option<AnyElement>,
    last: bool,
    dim: bool,
    indent: bool,
    top: bool,
    stack: bool,
    min_h: f32,
}

impl Row {
    /// A row labelled `label`.
    pub fn new(label: impl IntoElement) -> Self {
        Self {
            label: label.into_any_element(),
            help: None,
            meta: None,
            control: None,
            last: false,
            dim: false,
            indent: false,
            top: false,
            stack: false,
            min_h: 56.0,
        }
    }

    /// The line under the label.
    pub fn help(mut self, help: impl IntoElement) -> Self {
        self.help = Some(help.into_any_element());
        self
    }

    /// The small line under the help (a status, a time).
    pub fn meta(mut self, meta: impl IntoElement) -> Self {
        self.meta = Some(meta.into_any_element());
        self
    }

    /// The control on the right.
    pub fn control(mut self, control: impl IntoElement) -> Self {
        self.control = Some(control.into_any_element());
        self
    }

    /// The panel's last row: no rule under it.
    pub fn last(mut self, last: bool) -> Self {
        self.last = last;
        self
    }

    /// Faded: it does nothing while a switch above is off.
    pub fn dim(mut self, dim: bool) -> Self {
        self.dim = dim;
        self
    }

    /// Indented under a sub-heading.
    pub fn indent(mut self) -> Self {
        self.indent = true;
        self
    }

    /// The control aligned to the top (a tall row at compact).
    pub fn top(mut self, top: bool) -> Self {
        self.top = top;
        self
    }

    /// The control under the words, full width (compact).
    pub fn stack(mut self, stack: bool) -> Self {
        self.stack = stack;
        self
    }

    /// Its least height.
    pub fn min_h(mut self, min_h: f32) -> Self {
        self.min_h = min_h;
        self
    }

    /// The row.
    pub fn render(self, l: &Layout, t: &Waffle) -> Div {
        let words = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(px(2.0))
            .child(div().text_size(px(14.0)).line_height(px(20.0)).font_weight(FontWeight::MEDIUM).child(self.label))
            .children(self.help.map(|help| div().text_size(px(13.0)).line_height(px(19.0)).text_color(t.muted).child(help)))
            .children(self.meta.map(|meta| {
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.0))
                    .mt(px(2.0))
                    .text_size(px(12.0))
                    .line_height(px(18.0))
                    .text_color(t.muted)
                    .child(meta)
            }));
        div()
            .flex()
            .gap(px(if self.stack { 10.0 } else { 16.0 }))
            .min_h(px(self.min_h))
            .py(px(12.0))
            .when(self.stack, |r| r.flex_col())
            .when(!self.stack && self.top, |r| r.items_start())
            .when(!self.stack && !self.top, |r| r.items_center())
            .when(!self.last, |r| r.border_b_w(1.0).border_color(t.rule))
            .when(self.indent, |r| r.ml(px(if l.compact() { 14.0 } else { 22.0 })))
            .when(self.dim, |r| r.opacity(0.45))
            .child(words)
            .children(self.control)
    }
}

/// A sub-heading inside a panel ("Usage", "Chat").
pub fn subheading(text: &'static str, dim: bool, t: &Waffle) -> Div {
    div()
        .pt(px(14.0))
        .text_size(px(12.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(t.muted)
        .when(dim, |d| d.opacity(0.45))
        .child(text)
}

/// The button of a page's reset zone; the caller says what pressing it does.
pub fn reset_button(id: &'static str, l: &Layout, t: &Waffle) -> gpui::Stateful<Div> {
    button(id, "Reset to defaults…", None, Look::Danger, t).when(l.compact(), |b| b.w_full().justify_center())
}

/// The dashed zone at the end of a page: "Reset {area}", what goes back, and `reset`.
pub fn reset_zone(area: &str, what: &str, reset: impl IntoElement, l: &Layout, t: &Waffle) -> Div {
    let compact = l.compact();
    div()
        .flex()
        .gap(px(if compact { 12.0 } else { 16.0 }))
        .when(compact, |z| z.flex_col())
        .when(!compact, |z| z.items_center().py(px(16.0)).px(px(20.0)))
        .when(compact, |z| z.p(px(14.0)))
        .border_w(1.0)
        .border_dashed()
        .border_color(t.faint)
        .rounded(px(10.0))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .gap(px(2.0))
                .child(div().text_size(px(14.0)).font_weight(FontWeight::MEDIUM).child(format!("Reset {area}")))
                .child(div().text_size(px(13.0)).line_height(px(19.0)).text_color(t.muted).child(what.to_owned())),
        )
        .child(reset)
}
