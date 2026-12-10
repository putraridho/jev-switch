//! The one thing said about keys, the first time Flashboard opens: a toast with the two keys
//! that lead to the rest. The words come from the keymap, so a remapped key is named right.

use crate::domain::catalog::id;
use crate::domain::keymap::Keymap;

/// Remembers that the greeting was shown, so it is shown once.
pub trait Greeted: Send + Sync {
    /// Whether the greeting has been shown on this machine.
    fn seen(&self) -> bool;

    /// Notes that it was shown. On failure it may show again; nothing else changes.
    fn mark(&self);
}

/// The greeting's words ("Ctrl K for every command, ? for keys"), or `None` when the palette
/// has no key (the sentence would have nothing to say).
pub fn greeting(keymap: &Keymap) -> Option<String> {
    let palette = keymap.hint(id::PALETTE)?;
    let keys = keymap.hint(id::CHEATSHEET)?;
    // The cheatsheet's single key (?) is shorter than its modifier key, and what the design says.
    let keys = keymap.of(id::CHEATSHEET).find(|b| b.single).map_or(keys, |b| b.stroke.inline(keymap.platform()));
    Some(format!("{palette} for every command, {keys} for keys"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::platform::Platform;

    #[test]
    fn the_greeting_names_the_keys_of_this_system() {
        assert_eq!(greeting(&Keymap::defaults(Platform::Linux)).as_deref(), Some("Ctrl K for every command, ? for keys"));
        assert_eq!(greeting(&Keymap::defaults(Platform::Mac)).as_deref(), Some("⌘K for every command, ? for keys"));
    }

    #[test]
    fn a_palette_without_a_key_has_no_greeting() {
        let mut keymap = Keymap::defaults(Platform::Linux);
        keymap.rebind(id::PALETTE, None, false).expect("unbound");
        assert_eq!(greeting(&keymap), None);
    }
}
