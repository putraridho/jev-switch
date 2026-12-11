//! One keystroke, in GPUI's keymap shape (`secondary-shift-m`, `ctrl-tab`, `f6`) and as the
//! caps a person reads on their own system.

use super::platform::Platform;

/// The modifier keys of a stroke.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub struct Modifiers {
    /// Mod: ⌘ on macOS, Ctrl elsewhere (`secondary-`).
    pub primary: bool,
    /// The system's own key whatever the system (`cmd-`): ⌘ on macOS, Win or Super elsewhere.
    pub platform: bool,
    /// Ctrl itself, on every system (`ctrl-`).
    pub control: bool,
    /// Alt or Option.
    pub alt: bool,
    /// Shift.
    pub shift: bool,
}

impl Modifiers {
    /// The modifiers as `platform`'s keys: Mod folded into the key it is there.
    fn pressed_on(self, platform: Platform) -> Self {
        if platform.is_mac() {
            Self { primary: self.primary || self.platform, platform: false, ..self }
        } else {
            Self { primary: self.primary || self.control, control: false, ..self }
        }
    }
}

/// One keystroke: modifiers and a key named as GPUI names it (`k`, `1`, `tab`, `left`, `f6`).
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct Stroke {
    /// The modifiers held.
    pub modifiers: Modifiers,
    /// The key, lower case.
    pub key: String,
}

/// Why a keystroke could not be read.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StrokeError {
    /// Nothing there.
    Empty,
    /// A word before the key that is not a modifier.
    UnknownModifier(String),
}

impl Stroke {
    /// Reads `text` in GPUI's shape: modifiers joined to the key by `-`, in any order, the
    /// key last (`secondary-,`, `shift-f6`, `cmd-[`, `secondary--`).
    pub fn parse(text: &str) -> Result<Self, StrokeError> {
        let mut modifiers = Modifiers::default();
        let mut rest = text.trim();
        if rest.is_empty() {
            return Err(StrokeError::Empty);
        }
        while let Some((word, tail)) = rest.split_once('-').filter(|(word, tail)| !word.is_empty() && !tail.is_empty()) {
            match word.to_ascii_lowercase().as_str() {
                "secondary" => modifiers.primary = true,
                "cmd" | "super" | "win" | "meta" => modifiers.platform = true,
                "ctrl" | "control" => modifiers.control = true,
                "alt" | "option" => modifiers.alt = true,
                "shift" => modifiers.shift = true,
                other => return Err(StrokeError::UnknownModifier(other.to_owned())),
            }
            rest = tail;
        }
        Ok(Self { modifiers, key: rest.to_ascii_lowercase() })
    }

    /// The stroke as the keymap file writes it (`secondary-shift-m`); reads back with
    /// [`Stroke::parse`].
    pub fn text(&self) -> String {
        let m = self.modifiers;
        let mut text = String::new();
        for (on, word) in [(m.primary, "secondary"), (m.platform, "cmd"), (m.control, "ctrl"), (m.alt, "alt"), (m.shift, "shift")] {
            if on {
                text.push_str(word);
                text.push('-');
            }
        }
        text.push_str(&self.key);
        text
    }

    /// Whether the stroke needs no modifier but Shift: a single key, which the switch in
    /// Settings › Keyboard turns off (WCAG 2.1.4). Arrows, Enter, Esc, Tab and the F keys are
    /// not single keys: they always work.
    pub fn is_single(&self) -> bool {
        let m = self.modifiers;
        !(m.primary || m.platform || m.control || m.alt) && self.key.chars().count() == 1
    }

    /// Whether the stroke carries a modifier that is not Shift: what an "everywhere" command
    /// needs, so it still works while a text field takes every plain key.
    pub fn has_modifier(&self) -> bool {
        let m = self.modifiers;
        m.primary || m.platform || m.control || m.alt
    }

    /// The caps to draw, one per key: `["⌘", "⇧", "M"]` on a Mac, `["Ctrl", "Shift", "M"]`
    /// elsewhere.
    pub fn caps(&self, platform: Platform) -> Vec<String> {
        let m = self.modifiers;
        let mac = platform.is_mac();
        let mut caps = Vec::with_capacity(4);
        if m.primary {
            caps.push(if mac { "⌘" } else { "Ctrl" }.to_owned());
        }
        if m.platform {
            caps.push(match platform {
                Platform::Mac => "⌘",
                Platform::Windows => "Win",
                Platform::Linux => "Super",
            }
            .to_owned());
        }
        if m.control {
            caps.push(if mac { "⌃" } else { "Ctrl" }.to_owned());
        }
        if m.alt {
            caps.push(if mac { "⌥" } else { "Alt" }.to_owned());
        }
        if m.shift {
            caps.push(if mac { "⇧" } else { "Shift" }.to_owned());
        }
        caps.push(key_cap(&self.key, platform));
        caps
    }

    /// Whether `self` and `other` are the same press on `platform`. Mod is ⌘ on a Mac and Ctrl
    /// elsewhere, so `ctrl-c` and `secondary-c` are one press off a Mac (where a key held is
    /// read as Mod), and `cmd-k` and `secondary-k` are one press on it.
    pub fn same_press(&self, other: &Self, platform: Platform) -> bool {
        self.key == other.key && self.modifiers.pressed_on(platform) == other.modifiers.pressed_on(platform)
    }

    /// The stroke as one inline hint: `⌘J` on a Mac, `Ctrl J` elsewhere.
    pub fn inline(&self, platform: Platform) -> String {
        self.caps(platform).join(if platform.is_mac() { "" } else { " " })
    }
}

/// The cap for a key's name.
fn key_cap(key: &str, platform: Platform) -> String {
    match key {
        "enter" => "↵".to_owned(),
        "escape" => "Esc".to_owned(),
        "tab" => "Tab".to_owned(),
        "space" => "Space".to_owned(),
        "left" => "←".to_owned(),
        "right" => "→".to_owned(),
        "up" => "↑".to_owned(),
        "down" => "↓".to_owned(),
        "home" => "Home".to_owned(),
        "end" => "End".to_owned(),
        "pageup" => "PgUp".to_owned(),
        "pagedown" => "PgDn".to_owned(),
        "backspace" if platform.is_mac() => "⌫".to_owned(),
        "backspace" => "Backspace".to_owned(),
        "delete" => "Del".to_owned(),
        "-" => "−".to_owned(),
        key if key.len() > 1 && key.starts_with('f') && key[1..].chars().all(|c| c.is_ascii_digit()) => key.to_ascii_uppercase(),
        key => key.to_uppercase(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctrl_and_mod_are_one_press_off_a_mac_and_not_on_one() {
        let (ctrl_c, mod_c) = (stroke("ctrl-c"), stroke("secondary-c"));
        assert!(ctrl_c.same_press(&mod_c, Platform::Linux));
        assert!(ctrl_c.same_press(&mod_c, Platform::Windows));
        assert!(!ctrl_c.same_press(&mod_c, Platform::Mac));
        assert!(stroke("cmd-k").same_press(&stroke("secondary-k"), Platform::Mac));
        assert!(!ctrl_c.same_press(&stroke("ctrl-shift-c"), Platform::Linux));
    }

    fn stroke(text: &str) -> Stroke {
        Stroke::parse(text).expect("a stroke")
    }

    #[test]
    fn a_stroke_reads_back_as_written() {
        for text in ["secondary-k", "secondary-shift-m", "ctrl-tab", "f6", "shift-f6", "cmd-[", "secondary--", "secondary-,", "?", "shift-g"] {
            assert_eq!(stroke(text).text(), text);
        }
    }

    #[test]
    fn a_word_that_is_no_modifier_is_refused() {
        assert_eq!(Stroke::parse("hyper-k"), Err(StrokeError::UnknownModifier("hyper".into())));
        assert_eq!(Stroke::parse(""), Err(StrokeError::Empty));
    }

    #[test]
    fn mod_is_command_on_a_mac_and_ctrl_elsewhere() {
        let k = stroke("secondary-j");
        assert_eq!(k.inline(Platform::Mac), "⌘J");
        assert_eq!(k.inline(Platform::Linux), "Ctrl J");
        assert_eq!(k.inline(Platform::Windows), "Ctrl J");
        assert_eq!(stroke("secondary-shift-m").inline(Platform::Mac), "⌘⇧M");
        assert_eq!(stroke("secondary-shift-m").inline(Platform::Linux), "Ctrl Shift M");
    }

    #[test]
    fn ctrl_stays_ctrl_on_every_system() {
        assert_eq!(stroke("ctrl-tab").caps(Platform::Mac), ["⌃", "Tab"]);
        assert_eq!(stroke("ctrl-tab").caps(Platform::Linux), ["Ctrl", "Tab"]);
    }

    #[test]
    fn arrows_enter_and_function_keys_have_their_own_caps() {
        assert_eq!(stroke("alt-left").inline(Platform::Linux), "Alt ←");
        assert_eq!(stroke("alt-left").inline(Platform::Mac), "⌥←");
        assert_eq!(stroke("enter").inline(Platform::Linux), "↵");
        assert_eq!(stroke("f6").inline(Platform::Mac), "F6");
        assert_eq!(stroke("escape").inline(Platform::Mac), "Esc");
    }

    #[test]
    fn single_keys_are_the_plain_character_keys() {
        for text in ["j", "?", "1", "shift-g"] {
            assert!(stroke(text).is_single(), "{text}");
        }
        for text in ["down", "enter", "escape", "f6", "secondary-k", "ctrl-tab", "tab"] {
            assert!(!stroke(text).is_single(), "{text}");
        }
    }
}
