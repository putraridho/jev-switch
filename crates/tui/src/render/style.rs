//! Colour: whether to emit it, the SGR painters, and the per-provider palette.

use crate::render::ansi::RESET;

pub fn stdout_is_tty() -> bool {
    std::io::IsTerminal::is_terminal(&std::io::stdout())
}

pub fn stderr_is_tty() -> bool {
    std::io::IsTerminal::is_terminal(&std::io::stderr())
}

static LIGHT_BACKGROUND: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Tell the painters the terminal has a light background (`true`) or a dark one. Set once at
/// startup from [`background_from_env`] or by asking the terminal; dark until told.
pub fn set_light_background(light: bool) {
    LIGHT_BACKGROUND.store(light, std::sync::atomic::Ordering::Relaxed);
}

pub fn light_background() -> bool {
    LIGHT_BACKGROUND.load(std::sync::atomic::Ordering::Relaxed)
}

/// The terminal background the environment names: `JEV_THEME=light|dark`, else the
/// `COLORFGBG` hint (`15;0` is a dark terminal, `0;15` a light one). `None` when neither says.
pub fn background_from_env(theme: Option<&str>, colorfgbg: Option<&str>) -> Option<bool> {
    match theme.map(|t| t.trim().to_ascii_lowercase()).as_deref() {
        Some("light") => return Some(true),
        Some("dark") => return Some(false),
        _ => {}
    }
    let bg: u8 = colorfgbg?.rsplit(';').next()?.trim().parse().ok()?;
    Some(matches!(bg, 7 | 9..=15))
}

/// Whether and how to colour. Disabled means NOTHING is added to any string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    pub enabled: bool,
    /// The stream is a terminal. With colour off, text going to a terminal is still
    /// stripped of escape and control sequences (model output must not be able to
    /// retitle, clear or spoof the screen); only non-terminal output stays raw.
    pub terminal: bool,
}

impl Style {
    pub fn on() -> Self {
        Self { enabled: true, terminal: true }
    }

    pub fn off() -> Self {
        Self { enabled: false, terminal: false }
    }

    /// Colour for a stream, from the environment: `NO_COLOR` (non-empty) turns it off
    /// and beats everything; `CLICOLOR_FORCE` (non-empty, not `0`) turns it on even when
    /// piped; `TERM=dumb` turns it off; otherwise it follows whether the stream is a tty.
    pub fn detect(stream_is_tty: bool) -> Self {
        let var = |k: &str| std::env::var(k).ok();
        // `JEV_THEME=mono` is NO_COLOR by another name.
        let mono = crate::tty::accessibility::mono_theme(var("JEV_THEME").as_deref()).then(|| "1".to_string());
        Self::resolve(stream_is_tty, mono.or_else(|| var("NO_COLOR")).as_deref(), var("TERM").as_deref(), var("CLICOLOR_FORCE").as_deref())
    }

    /// The pure half of [`Style::detect`].
    pub fn resolve(stream_is_tty: bool, no_color: Option<&str>, term: Option<&str>, force: Option<&str>) -> Self {
        let enabled = if no_color.is_some_and(|v| !v.is_empty()) {
            false
        } else if force.is_some_and(|v| !v.is_empty() && v != "0") {
            true
        } else if term.is_some_and(|t| t == "dumb") {
            false
        } else {
            stream_is_tty
        };
        Self { enabled, terminal: stream_is_tty }
    }

    /// `s` in SGR `code`. Resets after the span, and re-opens the style after any
    /// reset inside `s`, so a coloured word inside a dim line does not end the dimming.
    pub(super) fn paint(&self, code: &str, s: &str) -> String {
        if !self.enabled || s.is_empty() {
            return s.to_string();
        }
        let reopen = format!("{RESET}\x1b[{code}m");
        format!("\x1b[{code}m{}{RESET}", s.replace(RESET, &reopen))
    }

    pub fn bold(&self, s: &str) -> String {
        self.paint("1", s)
    }
    pub fn reverse(&self, s: &str) -> String {
        self.paint("7", s)
    }
    pub fn dim(&self, s: &str) -> String {
        self.paint("2", s)
    }
    pub fn italic(&self, s: &str) -> String {
        self.paint("3", s)
    }
    /// A basic ANSI hue on a dark terminal, so the person's own palette applies. On a light one,
    /// a fixed darker shade from the 256 palette instead: the stock light palettes' yellow,
    /// green, cyan and magenta measure 1.7 to 4.1:1 on white, under the 4.5:1 text needs.
    fn hue(&self, ansi: &str, on_light: u8, s: &str) -> String {
        self.paint(&hue_code(ansi, on_light, light_background()), s)
    }
    pub fn red(&self, s: &str) -> String {
        self.paint("31", s)
    }
    /// #008700 on light: 4.7:1 on white.
    pub fn green(&self, s: &str) -> String {
        self.hue("32", GREEN_ON_LIGHT, s)
    }
    /// #875f00 on light: 5.7:1 on white.
    pub fn yellow(&self, s: &str) -> String {
        self.hue("33", YELLOW_ON_LIGHT, s)
    }
    pub fn blue(&self, s: &str) -> String {
        self.paint("34", s)
    }
    /// #af00af on light: 6.1:1 on white.
    pub fn magenta(&self, s: &str) -> String {
        self.hue("35", 127, s)
    }
    /// #005f87 on light: 7.0:1 on white.
    pub fn cyan(&self, s: &str) -> String {
        self.hue("36", 24, s)
    }
}

/// The 256-colour shades yellow and green take on a light background: #875f00 (5.7:1 on
/// white) and #008700 (4.7:1).
pub(crate) const YELLOW_ON_LIGHT: u8 = 94;
pub(crate) const GREEN_ON_LIGHT: u8 = 28;

/// The SGR code for a hue: the ANSI one on a dark terminal, the 256-palette shade on a light one.
pub(crate) fn hue_code(ansi: &str, on_light: u8, light: bool) -> String {
    if light {
        format!("38;5;{on_light}")
    } else {
        ansi.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::strip_ansi;
    use crate::render::test_facts::*;

    #[test]
    fn style_detection_table() {
        // (tty, NO_COLOR, TERM, CLICOLOR_FORCE) -> enabled
        for (tty, no_color, term, force, want) in [
            (true, None, Some("xterm-256color"), None, true),
            (false, None, Some("xterm-256color"), None, false),
            (true, Some("1"), Some("xterm"), None, false),
            (true, Some(""), Some("xterm"), None, true),
            (true, None, Some("dumb"), None, false),
            (true, None, None, None, true),
            (false, None, Some("xterm"), Some("1"), true),
            (false, None, Some("xterm"), Some("0"), false),
            (false, None, Some("xterm"), Some(""), false),
            (false, None, Some("dumb"), Some("1"), true),
            (true, Some("1"), Some("xterm"), Some("1"), false),
        ] {
            assert_eq!(Style::resolve(tty, no_color, term, force).enabled, want, "{tty} {no_color:?} {term:?} {force:?}");
        }
    }

    #[test]
    fn a_disabled_style_adds_nothing() {
        for f in [Style::bold, Style::dim, Style::red, Style::green, Style::yellow, Style::cyan, Style::magenta, Style::blue] {
            assert_eq!(f(&OFF, "text"), "text");
        }
    }

    #[test]
    fn an_enabled_style_wraps_and_resets() {
        assert_eq!(ON.bold("x"), "\x1b[1mx\x1b[0m");
        assert_eq!(ON.dim("x"), "\x1b[2mx\x1b[0m");
        assert_eq!(ON.red("x"), "\x1b[31mx\x1b[0m");
        assert_eq!(ON.green("x"), "\x1b[32mx\x1b[0m");
        assert_eq!(ON.yellow("x"), "\x1b[33mx\x1b[0m");
        assert_eq!(ON.cyan("x"), "\x1b[36mx\x1b[0m");
        assert_eq!(ON.magenta("x"), "\x1b[35mx\x1b[0m");
        assert_eq!(ON.blue("x"), "\x1b[34mx\x1b[0m");
        assert_eq!(ON.bold(""), "");
    }

    #[test]
    fn nested_styles_reopen_the_outer_one() {
        let s = ON.dim(&format!("a {} b", ON.red("x")));
        assert_eq!(s, "\x1b[2ma \x1b[31mx\x1b[0m\x1b[2m b\x1b[0m");
        assert_eq!(strip_ansi(&s), "a x b");
    }

    #[test]
    fn the_background_comes_from_the_theme_then_colorfgbg() {
        assert_eq!(background_from_env(Some("light"), Some("15;0")), Some(true));
        assert_eq!(background_from_env(Some("Dark"), Some("0;15")), Some(false));
        assert_eq!(background_from_env(None, Some("15;0")), Some(false));
        assert_eq!(background_from_env(None, Some("0;15")), Some(true));
        assert_eq!(background_from_env(Some("auto"), Some("0;default;15")), Some(true));
        assert_eq!(background_from_env(None, Some("garbage")), None);
        assert_eq!(background_from_env(None, None), None);
    }

    #[test]
    fn a_light_terminal_gets_darker_hues_and_a_dark_one_keeps_its_own_palette() {
        assert_eq!(hue_code("33", 94, false), "33");
        assert_eq!(hue_code("33", 94, true), "38;5;94");
    }
}
