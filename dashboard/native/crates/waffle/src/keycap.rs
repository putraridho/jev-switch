//! The keycap: a key hint drawn as a small physical key, a face with a lighter dish and a
//! darker lip below (canvas "Flashboard · Keycaps"). Every length is a share of the label's
//! size, so one key reads the same at 9.5 px beside a button's label and at 11.5 px in the
//! palette; hairlines keep a 1 px floor so they never vanish.

use gpui::{div, linear_color_stop, linear_gradient, prelude::*, BoxShadow, Div, Hsla, SharedString};

use crate::theme::{face, KeyFace, KeyTone, Mode, Waffle};
use crate::zoom::{px, Borders as _};

/// A key hint beside a label: buttons, the header, a list's group label.
pub const HINT: f32 = 9.5;
/// A key on its own: the palette, the cheatsheet, Settings › Keyboard.
pub const CAP: f32 = 11.5;

/// How the keys on one surface are drawn: which mode's keys, in which tone.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Caps {
    mode: Mode,
    tone: KeyTone,
}

impl Caps {
    /// Plain keys on `t`'s paper.
    pub fn on(t: &Waffle) -> Self {
        Self { mode: t.mode, tone: KeyTone::Plain }
    }

    /// Plain keys on a `surface` of its own (an ink button, the approval card): dark keys on a
    /// dark surface, light keys on a light one.
    pub fn over(surface: Hsla) -> Self {
        Self { mode: if surface.l < 0.5 { Mode::Dark } else { Mode::Light }, tone: KeyTone::Plain }
    }

    /// The same keys in `tone`.
    pub fn tone(self, tone: KeyTone) -> Self {
        Self { tone, ..self }
    }

    fn colors(self) -> KeyFace {
        KeyFace::of(self.mode, self.tone)
    }

    /// The colour of a hint written as text on the surface these keys are for: the coloured
    /// tones in their own colour (their label is drawn for the key's face, not the surface),
    /// the others quiet.
    pub fn label(self) -> Hsla {
        let k = self.colors();
        match self.tone {
            KeyTone::Decide | KeyTone::Alert => k.face,
            KeyTone::Dim => k.text,
            KeyTone::Plain | KeyTone::Row => k.text.opacity(0.55),
        }
    }
}

/// The sizes of a key whose label is `size` px: 1.92 em square at least (22 px at 11.5), a
/// 0.18 em lip, corners of 0.3 em on top and 0.42 em below.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    /// The key's height, lip included, and its least width.
    pub height: f32,
    /// Space either side of the label.
    pub pad: f32,
    /// The lip's depth.
    pub lip: f32,
    /// The top corners' radius.
    pub top: f32,
    /// The bottom corners' radius.
    pub bottom: f32,
    /// The ring and the shine.
    pub hairline: f32,
    /// Between the keys of a chord.
    pub gap: f32,
}

impl Metrics {
    /// The sizes for a label of `size` px.
    pub fn at(size: f32) -> Self {
        Self {
            height: (size * 1.92).round(),
            pad: size * 0.5,
            lip: (size * 0.18).round().max(1.0),
            top: size * 0.3,
            bottom: size * 0.42,
            hairline: (size * 0.06).max(1.0),
            gap: (size * 0.26).round().max(2.0),
        }
    }
}

/// One key: `label` in DM Mono at `size`.
pub fn keycap(label: impl Into<SharedString>, size: f32, caps: Caps) -> Div {
    let m = Metrics::at(size);
    let k = caps.colors();
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .min_w(px(m.height))
        .h(px(m.height))
        .px(px(m.pad))
        .rounded_tl(px(m.top))
        .rounded_tr(px(m.top))
        .rounded_bl(px(m.bottom))
        .rounded_br(px(m.bottom))
        .border_b_w(m.lip)
        .border_color(k.lip)
        .bg(linear_gradient(180.0, linear_color_stop(k.face, 0.0), linear_color_stop(k.dish, 1.0)))
        .shadow(vec![
            BoxShadow { color: k.shine, offset: gpui::point(px(0.0), px(m.hairline)), blur_radius: px(0.0), spread_radius: px(0.0), inset: true },
            BoxShadow { color: k.ring, offset: gpui::point(px(0.0), px(0.0)), blur_radius: px(0.0), spread_radius: px(m.hairline), inset: false },
        ])
        .font_family(face::MONO)
        .text_size(px(size))
        .line_height(px(size))
        .text_color(k.text)
        .whitespace_nowrap()
        .child(label.into())
}

/// A row of keys, `gap` apart for the size: one chord, ⌘ K.
pub fn keycaps<S: Into<SharedString>>(labels: impl IntoIterator<Item = S>, size: f32, caps: Caps) -> Div {
    div().flex().flex_none().items_center().gap(px(Metrics::at(size).gap)).children(labels.into_iter().map(move |label| keycap(label, size, caps)))
}

/// A hint as the keymap writes it ("⌘⇧M", "Ctrl Shift M", "3 · Esc") drawn as keys, chords
/// apart by a faint dot.
pub fn hint_caps(hint: &str, size: f32, caps: Caps) -> Div {
    let chords = keys(hint);
    let dot = caps.colors().text.opacity(0.55);
    let mut row = div().flex().flex_none().items_center().gap(px(Metrics::at(size).gap * 2.0));
    for (i, chord) in chords.into_iter().enumerate() {
        if i > 0 {
            row = row.child(div().text_size(px(size)).text_color(dot).child("·"));
        }
        row = row.child(keycaps(chord, size, caps));
    }
    row
}

/// The glyphs a Mac hint runs together before its key.
const MAC_MODIFIERS: [char; 4] = ['⌘', '⌃', '⌥', '⇧'];

/// The keys of a hint, chord by chord: "⌘⇧M" is ⌘, ⇧, M; "Ctrl Shift M" is Ctrl, Shift, M;
/// "3 · Esc" is two chords. The inverse of `Stroke::inline` (joined on a Mac, spaced elsewhere).
pub fn keys(hint: &str) -> Vec<Vec<String>> {
    hint.split(" · ")
        .map(str::trim)
        .filter(|chord| !chord.is_empty())
        .map(|chord| {
            if chord.contains(' ') {
                return chord.split_whitespace().map(str::to_owned).collect();
            }
            let mut out = Vec::new();
            let mut rest = chord;
            while let Some(first) = rest.chars().next().filter(|c| MAC_MODIFIERS.contains(c) && rest.chars().count() > 1) {
                out.push(first.to_string());
                rest = &rest[first.len_utf8()..];
            }
            out.push(rest.to_owned());
            out
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mac_hint_splits_its_modifier_glyphs() {
        assert_eq!(keys("⌘⇧M"), vec![vec!["⌘".to_owned(), "⇧".to_owned(), "M".to_owned()]]);
        assert_eq!(keys("⌃Tab"), vec![vec!["⌃".to_owned(), "Tab".to_owned()]]);
        assert_eq!(keys("⌘Space"), vec![vec!["⌘".to_owned(), "Space".to_owned()]]);
    }

    #[test]
    fn a_spelled_hint_splits_on_spaces_and_a_lone_glyph_stays_a_key() {
        assert_eq!(keys("Ctrl Shift M"), vec![vec!["Ctrl".to_owned(), "Shift".to_owned(), "M".to_owned()]]);
        assert_eq!(keys("⇧"), vec![vec!["⇧".to_owned()]]);
        assert_eq!(keys("Esc"), vec![vec!["Esc".to_owned()]]);
    }

    #[test]
    fn several_hints_are_several_chords() {
        assert_eq!(keys("3 · Esc"), vec![vec!["3".to_owned()], vec!["Esc".to_owned()]]);
        assert_eq!(keys("3 · Ctrl ↵"), vec![vec!["3".to_owned()], vec!["Ctrl".to_owned(), "↵".to_owned()]]);
    }

    #[test]
    fn the_palette_key_keeps_todays_22_px_and_2_px_lip() {
        let m = Metrics::at(CAP);
        assert_eq!((m.height, m.lip), (22.0, 2.0));
        assert_eq!(Metrics::at(HINT).lip, 2.0);
        assert!(Metrics::at(4.0).hairline >= 1.0 && Metrics::at(4.0).lip >= 1.0);
    }

    #[test]
    fn keys_over_a_dark_surface_are_dark_keys() {
        let light = Waffle::new(Mode::Light);
        assert_eq!(Caps::over(light.ink), Caps { mode: Mode::Dark, tone: KeyTone::Plain });
        assert_eq!(Caps::over(light.paper), Caps::on(&light));
    }

    #[test]
    fn every_tone_reads_its_label() {
        for mode in [Mode::Light, Mode::Dark] {
            for tone in [KeyTone::Plain, KeyTone::Row, KeyTone::Decide, KeyTone::Alert] {
                let k = KeyFace::of(mode, tone);
                assert!((k.face.l - k.text.l).abs() > 0.35, "{mode:?} {tone:?}");
                assert!(k.lip.l < k.face.l && k.dish.l >= k.face.l, "{mode:?} {tone:?}");
            }
        }
    }
}
