//! The bytes a key sends to the shell. While the terminal has focus every key goes to the
//! shell (Esc, Ctrl C, Ctrl L, Ctrl K too, so vim and readline work); only the chords the
//! panel keeps for itself ([`keeps`]) stay with the app.

/// The modifiers held with a key.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Mods {
    /// Control.
    pub control: bool,
    /// Alt or Option.
    pub alt: bool,
    /// Shift.
    pub shift: bool,
    /// The platform key: ⌘ on a Mac, the Windows key elsewhere.
    pub platform: bool,
}

impl Mods {
    /// The number xterm writes after `;` in a modified key: 1 plus shift, alt (2) and control (4).
    fn code(self) -> u8 {
        1 + u8::from(self.shift) + 2 * u8::from(self.alt) + 4 * u8::from(self.control)
    }

    fn any(self) -> bool {
        self.shift || self.alt || self.control
    }
}

/// What the panel keeps for itself while it has focus, whatever the shell would do with it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kept {
    /// Ctrl `: hide the terminal and give the page the keyboard back.
    Hide,
    /// Ctrl Shift `: a new tab.
    NewTab,
    /// The previous tab, or the next.
    Tab(bool),
    /// Copy the selection.
    Copy,
    /// Paste the clipboard.
    Paste,
    /// Put the selection into the message.
    AddToMessage,
}

/// The chord `key` with `mods` is kept by the panel as; `mac` says whose conventions apply
/// (⌘ copies on a Mac, Ctrl Shift C elsewhere).
pub fn keeps(key: &str, mods: Mods, mac: bool) -> Option<Kept> {
    let shortcut = if mac { mods.platform } else { mods.control && mods.shift };
    match key {
        "`" if mods.control && mods.shift => Some(Kept::NewTab),
        "`" if mods.control => Some(Kept::Hide),
        "pageup" if mods.control && !mods.shift => Some(Kept::Tab(false)),
        "pagedown" if mods.control && !mods.shift => Some(Kept::Tab(true)),
        "[" if mac && mods.platform && mods.shift => Some(Kept::Tab(false)),
        "]" if mac && mods.platform && mods.shift => Some(Kept::Tab(true)),
        "c" if shortcut && (mac || mods.shift) && !(mac && mods.shift) => Some(Kept::Copy),
        "v" if shortcut && (mac || mods.shift) && !(mac && mods.shift) => Some(Kept::Paste),
        "l" if mods.shift && (if mac { mods.platform } else { mods.control }) => Some(Kept::AddToMessage),
        _ => None,
    }
}

/// The bytes `key` (GPUI's name for it) sends, `typed` the text it types, with `mods`;
/// `app_cursor` is the cursor-keys mode a program asked for. `None`: not for the shell.
pub fn encode(key: &str, typed: Option<&str>, mods: Mods, app_cursor: bool) -> Option<Vec<u8>> {
    if mods.platform {
        return None;
    }
    let with_mods = |tail: &str, number: Option<u8>| -> Vec<u8> {
        match (number, mods.any()) {
            (Some(n), true) => format!("\x1b[{n};{}{tail}", mods.code()).into_bytes(),
            (Some(n), false) => format!("\x1b[{n}{tail}").into_bytes(),
            (None, true) => format!("\x1b[1;{}{tail}", mods.code()).into_bytes(),
            (None, false) => format!("\x1b[{tail}").into_bytes(),
        }
    };
    let arrow = |letter: &str| -> Vec<u8> {
        if app_cursor && !mods.any() {
            format!("\x1bO{letter}").into_bytes()
        } else {
            with_mods(letter, None)
        }
    };
    let bytes = match key {
        "enter" => vec![b'\r'],
        "tab" if mods.shift => b"\x1b[Z".to_vec(),
        "tab" => vec![b'\t'],
        "backspace" => vec![0x7f],
        "escape" => vec![0x1b],
        "up" => arrow("A"),
        "down" => arrow("B"),
        "right" => arrow("C"),
        "left" => arrow("D"),
        "home" => arrow("H"),
        "end" => arrow("F"),
        "pageup" => with_mods("~", Some(5)),
        "pagedown" => with_mods("~", Some(6)),
        "delete" => with_mods("~", Some(3)),
        "insert" => with_mods("~", Some(2)),
        "f1" => b"\x1bOP".to_vec(),
        "f2" => b"\x1bOQ".to_vec(),
        "f3" => b"\x1bOR".to_vec(),
        "f4" => b"\x1bOS".to_vec(),
        "f5" => with_mods("~", Some(15)),
        "f6" => with_mods("~", Some(17)),
        "f7" => with_mods("~", Some(18)),
        "f8" => with_mods("~", Some(19)),
        "f9" => with_mods("~", Some(20)),
        "f10" => with_mods("~", Some(21)),
        "f11" => with_mods("~", Some(23)),
        "f12" => with_mods("~", Some(24)),
        _ => return text(key, typed, mods),
    };
    Some(if mods.alt && bytes.len() == 1 { [&[0x1b][..], &bytes].concat() } else { bytes })
}

/// A key that types: a control letter with Ctrl, Esc-prefixed with Alt, else the text.
fn text(key: &str, typed: Option<&str>, mods: Mods) -> Option<Vec<u8>> {
    if mods.control {
        let letter = key.chars().next().filter(|_| key.chars().count() == 1);
        let code = match letter {
            Some(c @ 'a'..='z') => Some(c as u8 - b'a' + 1),
            Some('[') => Some(0x1b),
            Some('\\') => Some(0x1c),
            Some(']') => Some(0x1d),
            Some('^') | Some('6') => Some(0x1e),
            Some('_') | Some('-') => Some(0x1f),
            Some('@') | Some('2') => Some(0),
            _ if key == "space" => Some(0),
            _ => None,
        }?;
        return Some(if mods.alt { vec![0x1b, code] } else { vec![code] });
    }
    let typed = typed.filter(|text| !text.is_empty()).or_else(|| (key == "space").then_some(" "))?;
    Some(if mods.alt { [&[0x1b][..], typed.as_bytes()].concat() } else { typed.as_bytes().to_vec() })
}

/// What pasting `text` sends: wrapped in the bracketed-paste marks when the program asked.
pub fn paste(text: &str, bracketed: bool) -> Vec<u8> {
    let text = text.replace("\r\n", "\r").replace('\n', "\r");
    if bracketed {
        format!("\x1b[200~{text}\x1b[201~").into_bytes()
    } else {
        text.into_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Mods = Mods { control: false, alt: false, shift: false, platform: false };
    const CTRL: Mods = Mods { control: true, ..NONE };

    #[test]
    fn plain_keys_send_their_bytes() {
        assert_eq!(encode("a", Some("a"), NONE, false), Some(b"a".to_vec()));
        assert_eq!(encode("enter", None, NONE, false), Some(b"\r".to_vec()));
        assert_eq!(encode("escape", None, NONE, false), Some(vec![0x1b]));
        assert_eq!(encode("backspace", None, NONE, false), Some(vec![0x7f]));
        assert_eq!(encode("space", Some(" "), NONE, false), Some(b" ".to_vec()));
        assert_eq!(encode("é", Some("é"), NONE, false), Some("é".as_bytes().to_vec()));
    }

    #[test]
    fn control_letters_reach_the_shell() {
        assert_eq!(encode("c", None, CTRL, false), Some(vec![3]));
        assert_eq!(encode("l", None, CTRL, false), Some(vec![12]));
        assert_eq!(encode("k", None, CTRL, false), Some(vec![11]));
        assert_eq!(encode("[", None, CTRL, false), Some(vec![0x1b]));
    }

    #[test]
    fn arrows_follow_the_cursor_mode_and_modifiers() {
        assert_eq!(encode("up", None, NONE, false), Some(b"\x1b[A".to_vec()));
        assert_eq!(encode("up", None, NONE, true), Some(b"\x1bOA".to_vec()));
        assert_eq!(encode("left", None, CTRL, true), Some(b"\x1b[1;5D".to_vec()));
        assert_eq!(encode("delete", None, NONE, false), Some(b"\x1b[3~".to_vec()));
        assert_eq!(encode("pageup", None, Mods { shift: true, ..NONE }, false), Some(b"\x1b[5;2~".to_vec()));
        assert_eq!(encode("tab", None, Mods { shift: true, ..NONE }, false), Some(b"\x1b[Z".to_vec()));
    }

    #[test]
    fn alt_prefixes_escape_and_the_platform_key_stays_with_the_app() {
        assert_eq!(encode("b", Some("b"), Mods { alt: true, ..NONE }, false), Some(b"\x1bb".to_vec()));
        assert_eq!(encode("k", Some("k"), Mods { platform: true, ..NONE }, false), None);
        assert_eq!(encode("shift", None, NONE, false), None);
    }

    #[test]
    fn the_panel_keeps_its_own_chords() {
        let shift = Mods { shift: true, ..CTRL };
        assert_eq!(keeps("`", CTRL, false), Some(Kept::Hide));
        assert_eq!(keeps("`", shift, false), Some(Kept::NewTab));
        assert_eq!(keeps("pagedown", CTRL, false), Some(Kept::Tab(true)));
        assert_eq!(keeps("c", shift, false), Some(Kept::Copy));
        assert_eq!(keeps("c", CTRL, false), None, "Ctrl C stops the program");
        assert_eq!(keeps("v", shift, false), Some(Kept::Paste));
        assert_eq!(keeps("l", shift, false), Some(Kept::AddToMessage));
        let cmd = Mods { platform: true, ..NONE };
        assert_eq!(keeps("c", cmd, true), Some(Kept::Copy));
        assert_eq!(keeps("l", Mods { shift: true, ..cmd }, true), Some(Kept::AddToMessage));
        assert_eq!(keeps("[", Mods { shift: true, ..cmd }, true), Some(Kept::Tab(false)));
        assert_eq!(keeps("k", CTRL, false), None);
    }

    #[test]
    fn a_paste_is_bracketed_when_asked() {
        assert_eq!(paste("a\nb", false), b"a\rb".to_vec());
        assert_eq!(paste("a", true), b"\x1b[200~a\x1b[201~".to_vec());
    }
}
