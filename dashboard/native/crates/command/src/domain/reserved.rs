//! The keys each system keeps for itself ("Never bound" in the keyboard spec). Remapping
//! refuses them and names the system feature that owns them; the defaults are tested against
//! them.

use super::platform::Platform;
use super::stroke::Stroke;

/// A stroke as the hardware sees it: Mod already turned into ⌘ or Ctrl.
#[derive(Clone, Copy, Debug)]
struct Physical<'a> {
    /// ⌘ on a Mac; Win or Super elsewhere.
    system: bool,
    control: bool,
    alt: bool,
    shift: bool,
    key: &'a str,
}

impl<'a> Physical<'a> {
    fn of(stroke: &'a Stroke, platform: Platform) -> Self {
        let m = stroke.modifiers;
        Self {
            system: m.platform || (m.primary && platform.is_mac()),
            control: m.control || (m.primary && !platform.is_mac()),
            alt: m.alt,
            shift: m.shift,
            key: &stroke.key,
        }
    }

    /// Only the modifiers named, no others.
    fn is(&self, system: bool, control: bool, alt: bool, shift: bool, key: &str) -> bool {
        (self.system, self.control, self.alt, self.shift) == (system, control, alt, shift) && self.key == key
    }

    fn is_letter_or_digit(&self) -> bool {
        self.key.chars().count() == 1 && self.key.chars().all(|c| c.is_alphanumeric())
    }

    fn is_arrow(&self) -> bool {
        matches!(self.key, "left" | "right" | "up" | "down")
    }
}

/// The system feature that owns `stroke` on `platform`, or `None` when it is free to bind.
pub fn owner(stroke: &Stroke, platform: Platform) -> Option<&'static str> {
    let k = Physical::of(stroke, platform);
    if k.alt && k.is_letter_or_digit() && !k.system && !k.control {
        return Some(match platform {
            Platform::Mac => "typing a character (⌥A is å)",
            Platform::Windows | Platform::Linux => "the menu bar's mnemonics",
        });
    }
    match platform {
        Platform::Mac => mac(&k),
        Platform::Windows => windows(&k),
        Platform::Linux => linux(&k),
    }
}

fn mac(k: &Physical) -> Option<&'static str> {
    let pick = |system, control, alt, shift, key| k.is(system, control, alt, shift, key);
    match () {
        _ if pick(true, false, false, false, "tab") => Some("switching apps (⌘Tab)"),
        _ if pick(true, false, false, false, "`") => Some("switching windows (⌘`)"),
        _ if pick(true, false, false, false, "space") => Some("Spotlight (⌘Space)"),
        _ if pick(false, true, false, false, "space") => Some("switching the input source (⌃Space)"),
        _ if pick(true, false, false, false, "h") => Some("hiding the app (⌘H)"),
        _ if pick(true, false, true, false, "h") => Some("hiding the other apps (⌥⌘H)"),
        _ if pick(true, false, false, false, "m") => Some("minimising the window (⌘M)"),
        _ if pick(true, false, false, false, "q") => Some("quitting (⌘Q)"),
        _ if pick(true, false, false, false, "w") => Some("closing the window (⌘W)"),
        _ if k.system && k.shift && !k.control && !k.alt && matches!(k.key, "3" | "4" | "5") => Some("screenshots (⌘⇧3, 4, 5)"),
        _ if pick(true, true, false, false, "f") => Some("full screen (⌃⌘F)"),
        _ if pick(true, true, false, false, "q") => Some("locking the screen (⌃⌘Q)"),
        _ if pick(true, false, true, false, "escape") => Some("Force Quit (⌥⌘Esc)"),
        _ if k.control && !k.system && !k.alt && !k.shift && k.is_arrow() => Some("Spaces and Mission Control (⌃ and an arrow)"),
        _ if k.control && !k.system && !k.alt && k.is_letter_or_digit() && k.key != "c" => Some("editing text (⌃A, ⌃E, ⌃K, ⌃N, ⌃P …)"),
        _ => None,
    }
}

fn windows(k: &Physical) -> Option<&'static str> {
    let pick = |system, control, alt, shift, key| k.is(system, control, alt, shift, key);
    match () {
        _ if k.system => Some("the Windows key"),
        _ if pick(false, false, true, false, "tab") => Some("switching windows (Alt Tab)"),
        _ if pick(false, false, true, false, "f4") => Some("closing the window (Alt F4)"),
        _ if pick(false, false, true, false, "space") => Some("the window menu (Alt Space)"),
        _ if k.alt && !k.control && !k.is_arrow() => Some("menus (Alt opens them; with an arrow only)"),
        _ if pick(false, true, false, false, "escape") => Some("the Start menu (Ctrl Esc)"),
        _ if pick(false, true, false, true, "escape") => Some("Task Manager (Ctrl Shift Esc)"),
        _ if pick(false, true, true, false, "delete") => Some("the security screen (Ctrl Alt Del)"),
        _ if pick(false, true, false, false, "space") => Some("the input method (Ctrl Space)"),
        _ if pick(false, true, false, false, ".") => Some("the input method (Ctrl .)"),
        _ if k.control && k.alt && k.is_arrow() => Some("display rotation (Ctrl Alt and an arrow)"),
        _ if k.key == "printscreen" => Some("screenshots (PrtSc)"),
        _ => None,
    }
}

fn linux(k: &Physical) -> Option<&'static str> {
    let pick = |system, control, alt, shift, key| k.is(system, control, alt, shift, key);
    match () {
        _ if k.system => Some("the Super key"),
        _ if pick(false, false, true, false, "tab") => Some("switching windows (Alt Tab)"),
        _ if !k.control && !k.shift && k.alt && matches!(k.key, "f1" | "f2" | "f4" | "f7" | "f8") => Some("the window manager (Alt F1, F2, F4, F7, F8)"),
        _ if pick(false, true, true, false, "t") => Some("the terminal (Ctrl Alt T)"),
        _ if pick(false, true, true, false, "l") => Some("locking the screen (Ctrl Alt L)"),
        _ if pick(false, true, true, false, "delete") => Some("the session menu (Ctrl Alt Del)"),
        _ if k.control && k.alt && !k.shift && matches!(k.key, "f1" | "f2" | "f3" | "f4" | "f5" | "f6" | "f7") => Some("virtual terminals (Ctrl Alt F1 to F7)"),
        _ if k.control && k.alt && k.is_arrow() => Some("workspaces (Ctrl Alt and an arrow)"),
        _ if pick(false, true, false, true, "u") => Some("Unicode entry (Ctrl Shift U)"),
        _ if pick(false, true, false, false, ".") || pick(false, true, false, false, ";") => Some("the emoji picker (Ctrl . and Ctrl ;)"),
        _ if pick(false, true, false, false, "space") => Some("the input method (Ctrl Space)"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owned(text: &str, platform: Platform) -> bool {
        owner(&Stroke::parse(text).expect("a stroke"), platform).is_some()
    }

    #[test]
    fn mod_is_resolved_per_system_before_the_check() {
        assert!(owned("secondary-h", Platform::Mac), "⌘H hides the app");
        assert!(!owned("secondary-h", Platform::Linux), "Ctrl H is free there");
        assert!(owned("secondary-space", Platform::Windows));
        assert!(owned("secondary-shift-u", Platform::Linux));
        assert!(!owned("secondary-shift-u", Platform::Mac));
    }

    #[test]
    fn alt_with_a_letter_is_never_used() {
        for platform in [Platform::Mac, Platform::Windows, Platform::Linux] {
            assert!(owned("alt-a", platform));
        }
        assert!(!owned("alt-left", Platform::Linux), "Alt with an arrow is back");
        assert!(!owned("alt-left", Platform::Windows));
    }

    #[test]
    fn on_a_mac_ctrl_with_a_letter_edits_text_except_c() {
        assert!(owned("ctrl-k", Platform::Mac));
        assert!(!owned("ctrl-c", Platform::Mac));
        assert!(!owned("ctrl-tab", Platform::Mac));
        assert!(!owned("ctrl-k", Platform::Linux), "Ctrl K is a normal shortcut elsewhere");
    }

    #[test]
    fn the_system_key_is_never_bound() {
        assert!(owned("cmd-k", Platform::Windows));
        assert!(owned("cmd-k", Platform::Linux));
        assert!(!owned("cmd-[", Platform::Mac));
    }

    #[test]
    fn what_the_design_binds_is_free() {
        for text in ["secondary-k", "secondary-p", "secondary-j", "ctrl-tab", "secondary-1", "secondary-,", "f6", "shift-f6", "secondary-/", "secondary-r", "secondary-enter", "escape"] {
            for platform in [Platform::Mac, Platform::Windows, Platform::Linux] {
                assert!(!owned(text, platform), "{text} on {platform:?}");
            }
        }
    }
}
