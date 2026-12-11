//! How a key is written on a button or a hint: "⌘↵" on a Mac, "Ctrl ↵" elsewhere. The app
//! says once which system the keys are drawn for (a design frame's `--platform`); a build that
//! says nothing writes them for the system it runs on.

use gpui::{App, Global};

/// Keys are drawn for a Mac (⌘⇧↵) rather than spelled (Ctrl Shift ↵).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MacKeys(pub bool);

impl Global for MacKeys {}

/// The text for `keys` (`Mod`, `Ctrl`, `Shift`, `Enter`, `Esc` and a letter or sign): joined
/// symbols on a Mac, spelled words apart elsewhere.
pub fn chord(keys: &[&str], mac: bool) -> String {
    let word = |key: &str| match (key, mac) {
        ("Mod", true) => "⌘".to_owned(),
        ("Mod", false) => "Ctrl".to_owned(),
        ("Ctrl", true) => "⌃".to_owned(),
        ("Shift", true) => "⇧".to_owned(),
        ("Alt", true) => "⌥".to_owned(),
        ("Enter", _) => "↵".to_owned(),
        (other, _) => other.to_owned(),
    };
    keys.iter().map(|key| word(key)).collect::<Vec<_>>().join(if mac { "" } else { " " })
}

/// `keys` as the buttons write them on this app's system.
pub fn hint(keys: &[&str], cx: &App) -> String {
    chord(keys, is_mac(cx))
}

/// Whether the keys are drawn for a Mac.
pub fn is_mac(cx: &App) -> bool {
    cx.try_global::<MacKeys>().map_or(cfg!(target_os = "macos"), |mac| mac.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mac_joins_symbols_and_others_spell_words() {
        assert_eq!(chord(&["Mod", "Shift", "Enter"], true), "⌘⇧↵");
        assert_eq!(chord(&["Mod", "Shift", "Enter"], false), "Ctrl Shift ↵");
        assert_eq!(chord(&["Esc"], false), "Esc");
        assert_eq!(chord(&["Ctrl", "`"], true), "⌃`");
    }
}
