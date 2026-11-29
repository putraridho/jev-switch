//! The jev look: Flashboard's palette and the handful of shapes every screen is built from.
//!
//! The rules (see `docs/design/terminal.md`):
//! - Ink is the only accent. Nothing is filled: a selected row gets `▸` and full ink, the rest
//!   stay secondary. Rust (`alert`) means stopped or failed, amber (`decide`) means the person
//!   decides, green (`added`) marks added lines. Nothing else is coloured.
//! - Structure is drawn with rules: the header is threaded with them, section titles are spaced
//!   capitals set into a rule, a menu opens under one bright rule with its title set in it.
//! - Speakers sit in a left column (`you`, `opus`, `w1`), not behind a bar.
//! - Keys show as keycaps; meters are dots.
//!
//! Every painter is plain text when colour is off, and every state also has a glyph or a word,
//! so nothing depends on colour alone. Truecolor gets the exact palette, 256-colour the nearest
//! shades, 16-colour falls back to dim, bold, red, yellow, green and reverse video.

use crate::render::ansi::RESET;
use crate::render::{display_width, light_background, truncate_to_width, ColorDepth, Rgb, Style};

/// One theme's colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub bg: Rgb,
    pub panel: Rgb,
    pub raised: Rgb,
    pub ink: Rgb,
    pub secondary: Rgb,
    pub faint: Rgb,
    pub empty: Rgb,
    pub rule: Rgb,
    pub alert: Rgb,
    pub decide: Rgb,
    pub added: Rgb,
    pub del_bg: Rgb,
    pub add_bg: Rgb,
}

pub const DARK: Palette = Palette {
    bg: Rgb(0x15, 0x15, 0x17),
    panel: Rgb(0x1D, 0x1D, 0x20),
    raised: Rgb(0x26, 0x25, 0x29),
    ink: Rgb(0xF2, 0xEF, 0xE8),
    secondary: Rgb(0xB3, 0xAC, 0xA0),
    faint: Rgb(0x8A, 0x84, 0x78),
    empty: Rgb(0x4A, 0x48, 0x44),
    rule: Rgb(0x34, 0x33, 0x2F),
    alert: Rgb(0xEF, 0x7D, 0x61),
    decide: Rgb(0xE2, 0xAE, 0x4C),
    added: Rgb(0x9C, 0xCB, 0x8A),
    del_bg: Rgb(0x33, 0x20, 0x1B),
    add_bg: Rgb(0x1F, 0x2A, 0x1C),
};

pub const LIGHT: Palette = Palette {
    bg: Rgb(0xFA, 0xF8, 0xF4),
    panel: Rgb(0xEF, 0xEB, 0xE3),
    raised: Rgb(0xE6, 0xE1, 0xD6),
    ink: Rgb(0x1E, 0x1E, 0x22),
    secondary: Rgb(0x55, 0x50, 0x4A),
    faint: Rgb(0x7A, 0x74, 0x68),
    empty: Rgb(0xCF, 0xC9, 0xBC),
    rule: Rgb(0xDD, 0xD7, 0xCB),
    alert: Rgb(0xA8, 0x33, 0x1A),
    decide: Rgb(0x8A, 0x5A, 0x00),
    added: Rgb(0x2F, 0x6B, 0x27),
    del_bg: Rgb(0xF6, 0xDD, 0xD5),
    add_bg: Rgb(0xDD, 0xEB, 0xD6),
};

/// The palette for the terminal's background.
pub fn palette() -> Palette {
    if light_background() {
        LIGHT
    } else {
        DARK
    }
}

/// The colour roles. Each maps to a palette entry and to a 16-colour fallback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Ink,
    Secondary,
    Faint,
    Empty,
    Rule,
    Alert,
    Decide,
    Added,
}

/// Paints in the jev palette. Cheap to copy; build one per frame.
#[derive(Debug, Clone, Copy)]
pub struct Look {
    pub style: Style,
    pub depth: ColorDepth,
    pub palette: Palette,
}

impl Look {
    pub fn new(style: Style) -> Self {
        Self { style, depth: ColorDepth::detect(), palette: palette() }
    }

    /// For tests: a fixed depth and theme.
    pub fn with(style: Style, depth: ColorDepth, light: bool) -> Self {
        Self { style, depth, palette: if light { LIGHT } else { DARK } }
    }

    fn rgb(&self, role: Role) -> Rgb {
        let p = &self.palette;
        match role {
            Role::Ink => p.ink,
            Role::Secondary => p.secondary,
            Role::Faint => p.faint,
            Role::Empty => p.empty,
            Role::Rule => p.rule,
            Role::Alert => p.alert,
            Role::Decide => p.decide,
            Role::Added => p.added,
        }
    }

    /// The SGR for a role. 16-colour terminals get the person's own palette: ink is the
    /// default foreground, secondary and faint are dim, empty and rule are dim, alert red,
    /// decide yellow, added green.
    fn code(&self, role: Role) -> String {
        if self.depth == ColorDepth::Ansi16 {
            return match role {
                Role::Ink => "39",
                Role::Secondary | Role::Faint | Role::Empty | Role::Rule => "2",
                Role::Alert => "31",
                Role::Decide => "33",
                Role::Added => "32",
            }
            .to_string();
        }
        self.rgb(role).sgr(self.depth)
    }

    fn bg_code(&self, c: Rgb) -> Option<String> {
        match self.depth {
            ColorDepth::Ansi16 => None,
            d => Some(c.sgr(d).replacen("38;", "48;", 1)),
        }
    }

    pub fn paint(&self, role: Role, s: &str) -> String {
        if !self.style.enabled || s.is_empty() {
            return s.to_string();
        }
        let code = self.code(role);
        let reopen = format!("{RESET}\x1b[{code}m");
        format!("\x1b[{code}m{}{RESET}", s.replace(RESET, &reopen))
    }

    pub fn ink(&self, s: &str) -> String {
        self.paint(Role::Ink, s)
    }
    pub fn secondary(&self, s: &str) -> String {
        self.paint(Role::Secondary, s)
    }
    pub fn faint(&self, s: &str) -> String {
        self.paint(Role::Faint, s)
    }
    pub fn empty(&self, s: &str) -> String {
        self.paint(Role::Empty, s)
    }
    pub fn rule_ink(&self, s: &str) -> String {
        self.paint(Role::Rule, s)
    }
    pub fn alert(&self, s: &str) -> String {
        self.paint(Role::Alert, s)
    }
    pub fn decide(&self, s: &str) -> String {
        self.paint(Role::Decide, s)
    }
    pub fn added(&self, s: &str) -> String {
        self.paint(Role::Added, s)
    }
    /// Ink and bold: titles and the selected row.
    pub fn strong(&self, s: &str) -> String {
        if !self.style.enabled || s.is_empty() {
            return s.to_string();
        }
        format!("\x1b[1m{}", self.ink(s))
    }

    /// `s` on a background colour; plain (or reverse for `keycap`) on 16-colour terminals.
    fn on(&self, bg: Rgb, s: &str) -> String {
        if !self.style.enabled || s.is_empty() {
            return s.to_string();
        }
        match self.bg_code(bg) {
            Some(code) => format!("\x1b[{code}m{}\x1b[{code}m{RESET}", s.replace(RESET, &format!("{RESET}\x1b[{code}m"))),
            None => s.to_string(),
        }
    }
    pub fn on_raised(&self, s: &str) -> String {
        self.on(self.palette.raised, s)
    }
    pub fn on_panel(&self, s: &str) -> String {
        self.on(self.palette.panel, s)
    }
    /// A removed line in a diff: alert text on the removed tint.
    pub fn del_line(&self, s: &str) -> String {
        self.on(self.palette.del_bg, &self.alert(s))
    }
    /// An added line in a diff: added text on the added tint.
    pub fn add_line(&self, s: &str) -> String {
        self.on(self.palette.add_bg, &self.added(s))
    }

    /// A key as a keycap: ` esc ` in ink on the raised colour; reverse video on 16 colours,
    /// `[esc]` with colour off.
    pub fn keycap(&self, key: &str) -> String {
        if !self.style.enabled {
            return format!("[{key}]");
        }
        if self.depth == ColorDepth::Ansi16 {
            return format!("\x1b[7m {key} {RESET}");
        }
        self.on_raised(&self.ink(&format!(" {key} ")))
    }
}

/// Spaced capitals for a section or menu title: `team` → `TEAM`.
pub fn caps(s: &str) -> String {
    s.to_uppercase()
}

/// A rule of `n` columns.
pub fn rule(n: usize) -> String {
    "─".repeat(n)
}

/// A label set into a faint rule across `width`: `TEAM ────────────── 2 LIVE`. The label is
/// spaced capitals in faint; `right` (may be empty) sits flush right. Used for side-panel
/// sections and any titled block.
pub fn section(label: &str, right: &str, width: usize, lk: &Look) -> String {
    let label = caps(label);
    let right = caps(right);
    let lw = display_width(&label);
    let rw = if right.is_empty() { 0 } else { display_width(&right) + 1 };
    let fill = width.saturating_sub(lw + 1 + rw).max(1);
    let mut row = format!("{} {}", lk.faint(&label), lk.rule_ink(&rule(fill)));
    if !right.is_empty() {
        row.push(' ');
        row.push_str(&lk.faint(&right));
    }
    truncate_to_width(&row, width)
}

/// The header threaded with rules: `JEV ── folder ── branch ───────────── 14:02`. `parts` go
/// left to right after the brand, each separated by a short rule; `right` sits flush right
/// after a rule that fills the row.
pub fn header(brand: &str, parts: &[&str], right: &str, width: usize, lk: &Look) -> String {
    let mut row = lk.strong(&caps(brand));
    let mut used = display_width(brand);
    for (i, p) in parts.iter().enumerate() {
        if p.is_empty() {
            continue;
        }
        let piece = format!(" {} {}", lk.rule_ink("──"), if i == 0 { lk.secondary(p) } else { lk.faint(p) });
        let pw = 4 + display_width(p);
        if used + pw + display_width(right) + 4 > width {
            break;
        }
        row.push_str(&piece);
        used += pw;
    }
    let rw = display_width(right);
    let fill = width.saturating_sub(used + rw + 2).max(1);
    row.push(' ');
    row.push_str(&lk.rule_ink(&rule(fill)));
    if !right.is_empty() {
        row.push(' ');
        row.push_str(&lk.faint(right));
    }
    truncate_to_width(&row, width)
}

/// The speaker column's width: wide enough for `codex`, `sonnet`, `w12`.
pub const GUTTER: usize = 7;

/// A block with its speaker in the left column: `you    add retries…`. The speaker is faint;
/// `lines` are already painted and are cut to fit; continuation rows get an empty gutter.
pub fn gutter(speaker: &str, lines: &[String], width: usize, lk: &Look) -> Vec<String> {
    let body = width.saturating_sub(GUTTER);
    lines
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let who = if i == 0 { truncate_to_width(speaker, GUTTER - 1) } else { String::new() };
            let pad = GUTTER - display_width(&who);
            format!("{}{}{}", lk.faint(&who), " ".repeat(pad), truncate_to_width(l, body))
        })
        .collect()
}

/// A menu or sheet's top: one bright rule with the title set into it, `━━ MODEL ━━━━━━ now opus`.
/// Use [`menu_edge`] for the bottom.
pub fn menu_top(title: &str, right: &str, width: usize, lk: &Look) -> String {
    let title = caps(title);
    let tw = display_width(&title);
    let rw = if right.is_empty() { 0 } else { display_width(right) + 1 };
    let fill = width.saturating_sub(4 + tw + rw).max(1);
    let mut row = format!("{} {} {}", lk.ink("━━"), lk.strong(&title), lk.ink(&"━".repeat(fill)));
    if !right.is_empty() {
        row.push_str(&format!(" {}", lk.faint(right)));
    }
    truncate_to_width(&row, width)
}

/// A dashed divider inside a menu, before its detail.
pub fn dashed(width: usize, lk: &Look) -> String {
    lk.rule_ink(&"┄".repeat(width))
}

/// A list row's leading mark: `▸ ` when selected, two spaces otherwise. Pair with
/// [`Look::ink`] for the selected row and [`Look::secondary`] for the rest.
pub fn marker(selected: bool) -> &'static str {
    if selected {
        "▸ "
    } else {
        "  "
    }
}

/// A list row: the marker, then `text`, in ink when selected and secondary otherwise.
pub fn list_row(selected: bool, text: &str, width: usize, lk: &Look) -> String {
    let row = format!("{}{text}", marker(selected));
    truncate_to_width(&if selected { lk.ink(&row) } else { lk.secondary(&row) }, width)
}

/// Key hints as keycaps on one row: `[esc] interrupt   [ctrl p] commands`. Hints that do not
/// fit are left off whole.
pub fn keys(pairs: &[(&str, &str)], width: usize, lk: &Look) -> String {
    let mut row = String::new();
    let mut used = 0;
    for (k, does) in pairs {
        let cap = lk.keycap(k);
        let cw = display_width(&crate::render::strip_ansi(&cap));
        let piece_w = cw + 1 + display_width(does) + if used == 0 { 0 } else { 3 };
        if used + piece_w > width {
            break;
        }
        if used > 0 {
            row.push_str("   ");
        }
        row.push_str(&cap);
        row.push(' ');
        row.push_str(&lk.faint(does));
        used += piece_w;
    }
    row
}

/// A dot meter: `filled` of `total` dots in ink (or `role`), the rest in the empty colour.
pub fn dots(filled: usize, total: usize, role: Role, lk: &Look) -> String {
    let filled = filled.min(total);
    format!("{}{}", lk.paint(role, &"●".repeat(filled)), lk.empty(&"●".repeat(total - filled)))
}

/// A percentage as a ten-dot meter.
pub fn meter(pct: u8, lk: &Look) -> String {
    let filled = (usize::from(pct.min(100)) + 5) / 10;
    dots(filled, 10, Role::Ink, lk)
}

/// The mode word in spaced capitals: `EDIT`. Ask, auto and shell are amber (the person
/// decides), the rest ink.
pub fn mode_word(name: &str, lk: &Look) -> String {
    let w = caps(name);
    match name.to_ascii_lowercase().as_str() {
        "ask" | "auto" | "shell" => lk.decide(&w),
        _ => lk.ink(&w),
    }
}

/// The input line: `› text` (or a faint placeholder), and the underline beneath it in the
/// empty colour (ink while the field is focused for typing in a form). Returns both rows.
pub fn input_line(prompt: &str, text: &str, placeholder: &str, width: usize, focused_ink: bool, lk: &Look) -> [String; 2] {
    let shown = if text.is_empty() { lk.faint(placeholder) } else { text.to_string() };
    let top = truncate_to_width(&format!("{} {shown}", lk.ink(prompt)), width);
    let under = if focused_ink { lk.ink(&rule(width)) } else { lk.empty(&rule(width)) };
    [top, under]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::strip_ansi;

    fn plain() -> Look {
        Look::with(Style::off(), ColorDepth::TrueColor, false)
    }

    #[test]
    fn section_sets_label_into_rule() {
        let s = section("team", "2 live", 30, &plain());
        assert_eq!(display_width(&s), 30);
        assert!(s.starts_with("TEAM ─"));
        assert!(s.ends_with(" 2 LIVE"));
    }

    #[test]
    fn header_threads_parts() {
        let h = header("jev", &["~/p/jev", "main ±3"], "14:02", 60, &plain());
        assert!(h.starts_with("JEV ── ~/p/jev ── main ±3 ─"));
        assert!(h.ends_with(" 14:02"));
        assert_eq!(display_width(&h), 60);
    }

    #[test]
    fn gutter_puts_speaker_first_row_only() {
        let rows = gutter("codex", &["one".into(), "two".into()], 40, &plain());
        assert_eq!(rows[0], "codex  one");
        assert_eq!(rows[1], "       two");
    }

    #[test]
    fn keys_drop_whole_hints() {
        let k = keys(&[("esc", "interrupt"), ("ctrl p", "commands")], 20, &plain());
        assert_eq!(k, "[esc] interrupt");
    }

    #[test]
    fn meter_rounds_to_dots() {
        assert_eq!(strip_ansi(&meter(42, &plain())), "●●●●●●●●●●");
        assert_eq!(meter(42, &plain()).chars().filter(|c| *c == '●').count(), 10);
    }

    #[test]
    fn colour_paints_truecolor() {
        let lk = Look::with(Style::on(), ColorDepth::TrueColor, false);
        assert!(lk.alert("x").contains("38;2;239;125;97"));
        let light = Look::with(Style::on(), ColorDepth::TrueColor, true);
        assert!(light.alert("x").contains("38;2;168;51;26"));
    }

    #[test]
    fn sixteen_colours_fall_back() {
        let lk = Look::with(Style::on(), ColorDepth::Ansi16, false);
        assert!(lk.faint("x").starts_with("\x1b[2m"));
        assert!(lk.keycap("esc").contains("\x1b[7m"));
    }

    #[test]
    fn menu_top_fits() {
        let t = menu_top("model", "now opus", 40, &plain());
        assert!(t.starts_with("━━ MODEL ━"));
        assert!(t.ends_with(" now opus"));
        assert_eq!(display_width(&t), 40);
    }
}
