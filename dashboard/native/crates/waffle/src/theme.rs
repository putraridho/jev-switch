//! The Waffle Design System's tokens, by name (the spec's "Colour and type"). Code uses the
//! names; the hex values live only here.

use std::sync::LazyLock;

use gpui::{font, rgb, rgba, Font, FontFallbacks, Hsla, Window, WindowAppearance};

/// Each mode's tokens, converted to `Hsla` once: every view asks for them every frame.
static TOKENS: LazyLock<[Waffle; 2]> = LazyLock::new(|| [Waffle::build(Mode::Light), Waffle::build(Mode::Dark)]);

/// Light or dark.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    /// Paper `#faf8f4`, ink `#26262a`.
    Light,
    /// Paper `#1b1b1e`, ink `#ece9e2`.
    Dark,
}

impl Mode {
    /// Reads `light` or `dark`.
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            _ => None,
        }
    }
}

/// The colour tokens of one mode.
#[derive(Clone, Copy, Debug)]
pub struct Waffle {
    /// Light or dark.
    pub mode: Mode,
    /// Background.
    pub paper: Hsla,
    /// Text, the primary button, the approval card.
    pub ink: Hsla,
    /// Secondary text.
    pub muted: Hsla,
    /// Labels, hints, elapsed.
    pub faint: Hsla,
    /// Lines and borders.
    pub rule: Hsla,
    /// Selected row, shell box, active pill.
    pub chip: Hsla,
    /// ◆ waiting for you, the waiting border, the header count.
    pub decide: Hsla,
    /// ✗ stopped, removed lines, a failure, a number past the warn level.
    pub alert: Hsla,
    /// A meter's dots past the warn level.
    pub crit: Hsla,
    /// A reading that is no longer current (with a clock).
    pub stale: Hsla,
    /// A hovered row.
    pub hover: Hsla,
    /// A pressed or selected row.
    pub selected: Hsla,
    /// ✓ done, added lines.
    pub added: Hsla,
    /// Muted text on the ink card.
    pub on_ink_muted: Hsla,
    /// The command well on the ink card.
    pub well: Hsla,
    /// Command text in the well.
    pub well_text: Hsla,
    /// The destructive part of a command.
    pub well_alert: Hsla,
    /// The ring of a hollow step dot.
    pub empty_dot: Hsla,
    /// The desk under Settings' paper panels.
    pub desk: Hsla,
    /// A search match's highlight.
    pub mark: Hsla,
    /// Behind a dialog, a drawer or a sheet.
    pub scrim: Hsla,
    /// The faint shadow of a raised menu or a sticky bar.
    pub sheet: Hsla,
    /// The wide, soft shadow of a floating card (the turn outline's): `0 24px 64px`.
    pub shadow: Hsla,
    /// The tight shadow under it: `0 2px 8px`.
    pub shadow_near: Hsla,
}

impl Waffle {
    /// The tokens for `mode`.
    #[inline]
    pub fn new(mode: Mode) -> Self {
        match mode {
            Mode::Light => TOKENS[0],
            Mode::Dark => TOKENS[1],
        }
    }

    /// The tokens for `mode`, from their hex values.
    fn build(mode: Mode) -> Self {
        let c = |hex: u32| -> Hsla { rgb(hex).into() };
        let a = |hex: u32| -> Hsla { rgba(hex).into() };
        match mode {
            Mode::Light => Self {
                mode,
                paper: c(0xfaf8f4),
                ink: c(0x26262a),
                muted: c(0x625d54),
                faint: c(0x8a8377),
                rule: c(0xddd8cd),
                chip: c(0xefebe3),
                decide: c(0x8a5a00),
                alert: c(0xb3391c),
                crit: c(0xd9573a),
                stale: c(0x8a5a00),
                hover: c(0xf2f0ec),
                selected: c(0xe1dfdc),
                added: c(0x2f6b27),
                on_ink_muted: c(0xa29b90),
                well: c(0x3a3a3f),
                well_text: c(0xfaf8f4),
                well_alert: c(0xef8a72),
                empty_dot: c(0xcfc9bc),
                desk: c(0xf1eee7),
                mark: c(0xf2e2a9),
                scrim: a(0x26262a3d),
                sheet: a(0x26262a0f),
                shadow: a(0x26262a2e),
                shadow_near: a(0x26262a14),
            },
            Mode::Dark => Self {
                mode,
                paper: c(0x1b1b1e),
                ink: c(0xece9e2),
                muted: c(0xa29b90),
                faint: c(0x7c766b),
                rule: c(0x34332f),
                chip: c(0x262529),
                decide: c(0xd9a441),
                alert: c(0xe56e52),
                crit: c(0xe0664a),
                stale: c(0xd9a441),
                hover: c(0x232326),
                selected: c(0x343436),
                added: c(0x9ccb8a),
                on_ink_muted: c(0x625d54),
                well: c(0x1b1b1e),
                well_text: c(0xece9e2),
                well_alert: c(0xe56e52),
                empty_dot: c(0x4a4844),
                desk: c(0x141416),
                mark: c(0x5b4a1a),
                scrim: a(0x0000008f),
                sheet: a(0x00000040),
                shadow: a(0x00000080),
                shadow_near: a(0x0000004d),
            },
        }
    }
}

impl Waffle {
    /// A floating card's two shadows (`0 24px 64px` and `0 2px 8px`).
    pub fn card_shadow(&self) -> Vec<gpui::BoxShadow> {
        let layer = |color: Hsla, y: f32, blur: f32| gpui::BoxShadow { color, offset: gpui::point(crate::zoom::px(0.0), crate::zoom::px(y)), blur_radius: crate::zoom::px(blur), spread_radius: crate::zoom::px(0.0), inset: false };
        vec![layer(self.shadow, 24.0, 64.0), layer(self.shadow_near, 2.0, 8.0)]
    }

    /// The tokens for `window`: `mode` when it was forced (`--theme`, `JEV_THEME`), else the
    /// theme chosen in Settings ([`choose`]), else the system's appearance.
    pub fn for_window(mode: Option<Mode>, window: &Window) -> Self {
        Self::new(mode.or_else(chosen).unwrap_or(match window.appearance() {
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Mode::Dark,
            WindowAppearance::Light | WindowAppearance::VibrantLight => Mode::Light,
        }))
    }
}

/// What a keycap says by its colour (canvas "Flashboard · Keycaps").
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyTone {
    /// Every hint.
    Plain,
    /// A single key while the switch in Settings › Keyboard is off.
    Dim,
    /// On the selected row of a list.
    Row,
    /// Beside ◆ waiting for you.
    Decide,
    /// A clash in Settings › Keyboard.
    Alert,
}

/// A keycap's colours: everything follows from `face` by the OKLCH rule in the design
/// (lip = face's L − 0.08 − 0.09·light, dish = L + 0.08 − 0.03·light, text by contrast),
/// worked out once here so nothing does colour maths per frame.
#[derive(Clone, Copy, Debug)]
pub struct KeyFace {
    /// The key's top.
    pub face: Hsla,
    /// The edge below it, the key's depth.
    pub lip: Hsla,
    /// The face lifted, washed in towards the front edge.
    pub dish: Hsla,
    /// The label.
    pub text: Hsla,
    /// A hairline round the key, so a pale key holds on pale paper.
    pub ring: Hsla,
    /// A hairline of light along the top edge.
    pub shine: Hsla,
}

impl KeyFace {
    /// The colours of a `tone` key drawn for `mode`.
    pub fn of(mode: Mode, tone: KeyTone) -> Self {
        let c = |hex: u32| -> Hsla { rgb(hex).into() };
        let a = |hex: u32| -> Hsla { rgba(hex).into() };
        let [face, lip, dish, text, ring, shine] = match (mode, tone) {
            (Mode::Light, KeyTone::Plain) => [c(0xfdfbf7), c(0xc9c4bb), c(0xffffff), c(0x26262a), a(0x26262a1a), a(0xfffffff2)],
            (Mode::Light, KeyTone::Dim) => [c(0xfdfbf7), c(0xdcd7ce), c(0xffffff), c(0xa39c90), a(0x26262a12), a(0xfffffff2)],
            (Mode::Light, KeyTone::Row) => [c(0xefedea), c(0xb5b2ae), c(0xfbf9f6), c(0x26262a), a(0x26262a1a), a(0xffffffb3)],
            (Mode::Light, KeyTone::Decide) => [c(0x8a5a00), c(0x6b3f00), c(0xa37127), c(0xffffff), a(0x26262a1f), a(0xffffff38)],
            (Mode::Light, KeyTone::Alert) => [c(0xb3391c), c(0x8e1c00), c(0xcf5336), c(0xffffff), a(0x26262a1f), a(0xffffff38)],
            (Mode::Dark, KeyTone::Plain) => [c(0x2b2a2e), c(0x141316), c(0x3f3e43), c(0xece9e2), a(0xffffff17), a(0xffffff1a)],
            (Mode::Dark, KeyTone::Dim) => [c(0x242327), c(0x151417), c(0x2f2e32), c(0x6c665c), a(0xffffff0f), a(0xffffff0d)],
            (Mode::Dark, KeyTone::Row) => [c(0x3a393d), c(0x1e1e21), c(0x4d4c50), c(0xece9e2), a(0xffffff1a), a(0xffffff1f)],
            (Mode::Dark, KeyTone::Decide) => [c(0xd9a441), c(0xa27000), c(0xeab453), c(0x26262a), a(0xffffff1a), a(0xffffff4d)],
            (Mode::Dark, KeyTone::Alert) => [c(0xe56e52), c(0xb2402a), c(0xf3876a), c(0x26262a), a(0xffffff1a), a(0xffffff4d)],
        };
        Self { face, lip, dish, text, ring, shine }
    }
}

/// The theme Settings chose: 0 follows the system, 1 is light, 2 is dark.
static CHOSEN: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Sets the theme every window follows when none was forced: `None` follows the system.
pub fn choose(mode: Option<Mode>) {
    let code = match mode {
        None => 0,
        Some(Mode::Light) => 1,
        Some(Mode::Dark) => 2,
    };
    CHOSEN.store(code, std::sync::atomic::Ordering::Relaxed);
}

/// The theme Settings chose, `None` when it follows the system.
pub fn chosen() -> Option<Mode> {
    match CHOSEN.load(std::sync::atomic::Ordering::Relaxed) {
        1 => Some(Mode::Light),
        2 => Some(Mode::Dark),
        _ => None,
    }
}

/// The root font of every window: DM Sans, falling back to the marks face for ◆ ● ✓ ✗ → ▸.
pub fn root_font() -> Font {
    let mut root = font(face::SANS);
    root.fallbacks = Some(FontFallbacks::from_fonts(vec![face::MARKS.to_owned()]));
    root
}

/// The typefaces (spec: "Face").
pub mod face {
    /// All UI text.
    pub const SANS: &str = "DM Sans";
    /// Commands, paths, key hints, elapsed, the step count.
    pub const MONO: &str = "DM Mono";
    /// DM Mono drawn at 90% of the size asked for: code inside prose (13.5 in 15, 13 in
    /// 14.5), since a line of GPUI text has one size.
    pub const MONO_90: &str = "DM Mono 90";
    /// DM Mono at 96%: the repo inside a 12.5 px line (12 px in the design).
    pub const MONO_96: &str = "DM Mono 96";
    /// Titles and speaker names.
    pub const SERIF: &str = "Instrument Serif";
    /// The state marks (◆ ● ✓ ✗ → ▸ ⇧ ↵), which the faces above do not carry.
    pub const MARKS: &str = "Waffle Marks";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kept_tokens_are_each_modes_own() {
        for mode in [Mode::Light, Mode::Dark] {
            let (kept, built) = (Waffle::new(mode), Waffle::build(mode));
            assert_eq!(kept.mode, mode);
            assert_eq!((kept.paper, kept.ink, kept.sheet), (built.paper, built.ink, built.sheet));
        }
    }
}

/// The app mark's colours: the app icon's own (`packaging/icons`), the same on both themes.
pub mod brand {
    use gpui::{Hsla, Rgba};

    const fn hex(hex: u32) -> Rgba {
        Rgba { r: ((hex >> 16) & 0xff) as f32 / 255.0, g: ((hex >> 8) & 0xff) as f32 / 255.0, b: (hex & 0xff) as f32 / 255.0, a: 1.0 }
    }

    /// The red square.
    pub const RED: Hsla = to_hsla(hex(0xd2563a));
    /// The salmon stripes.
    pub const SALMON: Hsla = to_hsla(hex(0xee8768));
    /// The paper stripes.
    pub const PAPER: Hsla = to_hsla(hex(0xfcf9f6));

    const fn to_hsla(c: Rgba) -> Hsla {
        // Hsla from Rgba is not const; the mark's colours are converted once, by hand, here.
        let (r, g, b) = (c.r, c.g, c.b);
        let max = if r > g { if r > b { r } else { b } } else if g > b { g } else { b };
        let min = if r < g { if r < b { r } else { b } } else if g < b { g } else { b };
        let l = (max + min) / 2.0;
        if max == min {
            return Hsla { h: 0.0, s: 0.0, l, a: 1.0 };
        }
        let d = max - min;
        let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
        let h = if max == r {
            (g - b) / d + if g < b { 6.0 } else { 0.0 }
        } else if max == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        Hsla { h: h / 6.0, s, l, a: 1.0 }
    }
}
