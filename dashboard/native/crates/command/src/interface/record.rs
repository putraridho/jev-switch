//! Recording a key for Settings › Keyboard: what GPUI reports for a key press, as a stroke.

use gpui::Keystroke;

use crate::domain::platform::Platform;
use crate::domain::stroke::{Modifiers, Stroke};

/// The stroke `keystroke` is, as the keymap names it: Ctrl is Mod on Windows and Linux, ⌘ is
/// Mod on a Mac, and the other of the two stays itself. `None` for a modifier pressed alone.
pub fn stroke_of(keystroke: &Keystroke, platform: Platform) -> Option<Stroke> {
    let key = keystroke.key.as_str();
    if matches!(key, "" | "shift" | "control" | "alt" | "platform" | "function" | "capslock") {
        return None;
    }
    let held = keystroke.modifiers;
    let mac = platform.is_mac();
    let modifiers = Modifiers {
        primary: if mac { held.platform } else { held.control },
        platform: !mac && held.platform,
        control: mac && held.control,
        alt: held.alt,
        shift: held.shift,
    };
    Some(Stroke { modifiers, key: key.to_ascii_lowercase() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(text: &'static str) -> Keystroke {
        Keystroke::parse(text).expect("a keystroke")
    }

    #[test]
    fn ctrl_is_mod_off_a_mac_and_cmd_is_mod_on_one() {
        assert_eq!(stroke_of(&press("ctrl-k"), Platform::Linux).map(|s| s.text()).as_deref(), Some("secondary-k"));
        assert_eq!(stroke_of(&press("cmd-k"), Platform::Mac).map(|s| s.text()).as_deref(), Some("secondary-k"));
        assert_eq!(stroke_of(&press("ctrl-tab"), Platform::Mac).map(|s| s.text()).as_deref(), Some("ctrl-tab"));
    }

    #[test]
    fn a_modifier_alone_is_not_a_stroke() {
        assert_eq!(stroke_of(&press("shift"), Platform::Linux), None);
    }
}
