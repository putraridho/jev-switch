//! The approval card: a dark card that stops a turn until you answer. Its head (the provider in
//! serif, what it wants, why it asked), the command well, and its two kinds of action button.
//! The agents monitor's peek and Chat's composer slot both draw it; each sets its own radius
//! and padding on [`card`] and adds its own body.

use gpui::{div, font, prelude::*, Div, Hsla, SharedString, Stateful, StyledText, TextRun};
use crate::zoom::Borders;
use crate::zoom::px;

use crate::button::{button, Look};
use crate::keycap::Caps;
use crate::theme::{face, Mode, Waffle};

/// Which dark surface the card sits on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Surface {
    /// An ink card in both modes, so it reads as light on a dark page (the agents monitor).
    Inverse,
    /// An ink card on light paper; on dark paper a chip-filled card with a rule border (Chat).
    Panel,
}

/// The colours of one card, from the Waffle tokens.
#[derive(Clone, Copy, Debug)]
pub struct CardColors {
    /// The card's fill.
    pub fill: Hsla,
    /// Its border, when it has one.
    pub border: Option<Hsla>,
    /// Text on the card.
    pub text: Hsla,
    /// Secondary text on the card: the note, explanations, the well's `$ `.
    pub muted: Hsla,
    /// The command well.
    pub well: Hsla,
    /// Text in the well.
    pub well_text: Hsla,
    /// The destructive part of a command.
    pub well_alert: Hsla,
    /// Added lines and their count.
    pub added: Hsla,
    /// Removed lines, their count and a warning (outside the folder).
    pub removed: Hsla,
    /// The primary action's fill ("Allow once").
    pub primary_fill: Hsla,
    /// The primary action's label.
    pub primary_text: Hsla,
    /// The border of the other actions.
    pub ghost_border: Hsla,
}

impl CardColors {
    /// The colours of a card on `surface` in `t`'s mode.
    pub fn new(surface: Surface, t: &Waffle) -> Self {
        // Added and removed lines read on a dark card in both modes: the dark mode's tokens.
        let dark = Waffle::new(Mode::Dark);
        let inverse = Self {
            fill: t.ink,
            border: None,
            text: t.paper,
            muted: t.on_ink_muted,
            well: t.well,
            well_text: t.well_text,
            well_alert: t.well_alert,
            added: dark.added,
            removed: dark.alert,
            primary_fill: t.paper,
            primary_text: t.ink,
            ghost_border: t.on_ink_muted,
        };
        match (surface, t.mode) {
            (Surface::Inverse, _) | (Surface::Panel, Mode::Light) => inverse,
            (Surface::Panel, Mode::Dark) => Self {
                fill: t.chip,
                border: Some(t.rule),
                text: t.ink,
                muted: t.muted,
                well: t.paper,
                well_text: t.ink,
                well_alert: t.alert,
                primary_fill: t.ink,
                primary_text: t.chip,
                ghost_border: t.muted,
                ..inverse
            },
        }
    }

    /// The keys of the hint on an action of `kind`: on the primary action's fill, else on
    /// the card.
    pub fn hint(&self, kind: Action) -> Caps {
        Caps::over(match kind {
            Action::Primary => self.primary_fill,
            Action::Ghost => self.fill,
        })
    }
}

/// The card: a column 12 px apart in `c`'s fill and text. The caller sets the radius and
/// padding.
pub fn card(c: &CardColors) -> Div {
    let card = div().flex().flex_col().gap(px(12.0)).bg(c.fill).text_color(c.text);
    match c.border {
        Some(border) => card.border_w(1.0).border_color(border),
        None => card,
    }
}

/// How the head is set: the provider's serif size, the space after it, and how far the
/// smaller words and note drop to sit on the serif's baseline (GPUI centres each line in its
/// box rather than aligning baselines).
#[derive(Clone, Copy, Debug)]
pub struct HeadType {
    /// The provider's size in Instrument Serif.
    pub name: f32,
    /// The space between the provider and what it wants.
    pub gap: f32,
    /// How far the 15 px words drop.
    pub words_drop: f32,
    /// How far the 12 px note drops.
    pub note_drop: f32,
}

/// The head: the provider in serif, what it wants in 15 px, and why it asked (12 px, muted) on
/// the right.
pub fn head(name: impl Into<SharedString>, words: impl Into<SharedString>, note: impl Into<SharedString>, kind: HeadType, c: &CardColors) -> Div {
    div()
        .flex()
        .items_baseline()
        .gap(px(kind.gap))
        .text_size(px(15.0))
        .child(div().font_family(face::SERIF).text_size(px(kind.name)).child(name.into()))
        .child(div().relative().top(px(kind.words_drop)).child(words.into()))
        .child(div().relative().top(px(kind.note_drop)).ml_auto().text_size(px(12.0)).text_color(c.muted).child(note.into()))
}

/// A mono run of `len` bytes in `color`.
pub fn run(len: usize, color: Hsla) -> TextRun {
    TextRun { len, font: font(face::MONO), color, background_color: None, underline: None, strikethrough: None }
}

/// The command in its well (pad 10 12, r 6, DM Mono 13 on 20): `$ ` muted, the destructive
/// part (when the command starts with it) in well alert, the rest in well text.
pub fn command_well(command: &str, destructive: Option<&str>, c: &CardColors) -> Div {
    let prompt = "$ ";
    let (destructive, rest) = match destructive {
        Some(part) if command.starts_with(part) => (part, &command[part.len()..]),
        _ => ("", command),
    };
    let runs = [run(prompt.len(), c.muted), run(destructive.len(), c.well_alert), run(rest.len(), c.well_text)]
        .into_iter()
        .filter(|run| run.len > 0)
        .collect();
    well(c).child(StyledText::new(format!("{prompt}{destructive}{rest}")).with_runs(runs))
}

/// The empty well: pad 10 12, r 6, DM Mono 13 on 20, in well text.
pub fn well(c: &CardColors) -> Div {
    div()
        .py(px(10.0))
        .px(px(12.0))
        .rounded(px(6.0))
        .bg(c.well)
        .font_family(face::MONO)
        .text_size(px(13.0))
        .line_height(px(20.0))
        .text_color(c.well_text)
}

/// The two kinds of action on the card.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    /// Filled: "Allow once".
    Primary,
    /// Outlined: "Always allow…", "Deny".
    Ghost,
}

/// An action button on the card (a Waffle button in the card's colours). Add a key hint with
/// `key_hint(text, c.hint(kind))`.
pub fn action(id: impl Into<SharedString>, label: &str, kind: Action, c: &CardColors, t: &Waffle) -> Stateful<Div> {
    let base = button(id, label, None, Look::Default, t);
    match kind {
        Action::Primary => base.bg(c.primary_fill).border_color(c.primary_fill).text_color(c.primary_text),
        Action::Ghost => base.bg(gpui::transparent_black()).border_color(c.ghost_border).text_color(c.text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panel_matches_the_inverse_card_in_light_mode() {
        let t = Waffle::new(Mode::Light);
        let (panel, inverse) = (CardColors::new(Surface::Panel, &t), CardColors::new(Surface::Inverse, &t));
        assert_eq!(panel.fill, inverse.fill);
        assert_eq!(panel.well, inverse.well);
        assert!(panel.border.is_none());
    }

    #[test]
    fn a_dark_panel_is_a_bordered_chip_with_an_ink_primary() {
        let t = Waffle::new(Mode::Dark);
        let panel = CardColors::new(Surface::Panel, &t);
        assert_eq!(panel.fill, t.chip);
        assert_eq!(panel.border, Some(t.rule));
        assert_eq!(panel.primary_fill, t.ink);
        assert_eq!(panel.hint(Action::Ghost), Caps::over(t.chip));
        assert_eq!(panel.hint(Action::Primary), Caps::over(t.ink));
        assert_eq!(CardColors::new(Surface::Inverse, &t).fill, t.ink);
    }
}
