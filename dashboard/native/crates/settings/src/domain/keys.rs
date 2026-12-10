//! Settings › Keyboard: the rows of one group of commands, and what pressing keys while one
//! row is being recorded means. The keys themselves live in `flashboard-command`'s keymap.

use command::domain::keymap::Refusal;
use command::{Group, Keymap, Stroke};

/// One command's row.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeyRow {
    /// The command (its GPUI action's name).
    pub action: &'static str,
    /// What it does.
    pub title: &'static str,
    /// Its keys that always work.
    pub keys: Vec<Stroke>,
    /// Its single keys, which the switch turns off.
    pub singles: Vec<Stroke>,
    /// Whether the keys differ from the defaults ("↺ Reset" instead of "Default").
    pub changed: bool,
    /// The default key as one hint ("F6"), for "Changed from F6" under a changed row.
    pub default_hint: Option<String>,
}

/// The rows of `group`, in the catalog's order.
pub fn rows(keymap: &Keymap, group: Group) -> Vec<KeyRow> {
    command::catalog::CATALOG
        .iter()
        .filter(|def| def.group == group)
        .map(|def| {
            let (singles, keys): (Vec<_>, Vec<_>) = keymap.of(def.action).partition(|b| b.single);
            KeyRow {
                action: def.action,
                title: def.title,
                keys: keys.into_iter().map(|b| b.stroke.clone()).collect(),
                singles: singles.into_iter().map(|b| b.stroke.clone()).collect(),
                changed: keymap.changed(def.action),
                default_hint: def.keys_for(keymap.platform().is_mac()).first().and_then(|text| Stroke::parse(text).ok()).map(|stroke| stroke.inline(keymap.platform())),
            }
        })
        .collect()
}

/// A row being recorded.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Recording {
    /// The command whose keys are being chosen.
    pub action: &'static str,
    /// The keys pressed that cannot be taken as they are, and why.
    pub refused: Option<(Stroke, Refusal)>,
}

/// What one key press does to a recording.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Press {
    /// Escape: stop recording.
    Cancel,
    /// Backspace: the command keeps no key of its own.
    Remove,
    /// These keys are free: the command takes them.
    Take(Stroke),
    /// These keys cannot be taken; the row says why (and offers to take them over when another
    /// command has them).
    Refuse(Stroke, Refusal),
}

/// What pressing `stroke` means while `action` is recorded.
pub fn press(keymap: &Keymap, action: &str, stroke: Stroke) -> Press {
    let bare = !stroke.has_modifier();
    match stroke.key.as_str() {
        "escape" if bare => Press::Cancel,
        "backspace" if bare => Press::Remove,
        _ => match keymap.refusal(action, &stroke) {
            Some(refusal) => Press::Refuse(stroke, refusal),
            None => Press::Take(stroke),
        },
    }
}

/// The switch's help line.
pub fn single_help(on: bool) -> &'static str {
    if on {
        "On. J, K, G, H, L, R, ?, [ ] and the digits work without a modifier."
    } else {
        "Off. Arrows, Enter, Esc and the Mod shortcuts still work."
    }
}

/// The clash the design shows (frame 08): "Next agent waiting for you" being given the keys of
/// the side list.
pub fn design_clash(keymap: &Keymap) -> Option<Recording> {
    let stroke = Stroke::parse(command::catalog::find(command::catalog::id::TOGGLE_SIDE)?.keys.first()?).ok()?;
    match press(keymap, command::catalog::id::NEXT_WAITING, stroke) {
        Press::Refuse(stroke, refusal) => Some(Recording { action: command::catalog::id::NEXT_WAITING, refused: Some((stroke, refusal)) }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use command::Platform;

    fn stroke(text: &str) -> Stroke {
        Stroke::parse(text).expect("a stroke")
    }

    #[test]
    fn a_group_lists_its_commands_with_their_keys() {
        let keymap = Keymap::defaults(Platform::Linux);
        let rows = rows(&keymap, Group::Everywhere);
        let palette = rows.iter().find(|row| row.title == "Command palette").expect("the palette");
        assert_eq!(palette.keys, [stroke("secondary-k")]);
        assert!(!palette.changed);
    }

    #[test]
    fn escape_cancels_and_backspace_removes() {
        let keymap = Keymap::defaults(Platform::Linux);
        assert_eq!(press(&keymap, command::catalog::id::PALETTE, stroke("escape")), Press::Cancel);
        assert_eq!(press(&keymap, command::catalog::id::PALETTE, stroke("backspace")), Press::Remove);
    }

    #[test]
    fn keys_another_command_has_are_refused_with_its_name() {
        let keymap = Keymap::defaults(Platform::Linux);
        match press(&keymap, command::catalog::id::NEXT_WAITING, stroke("secondary-k")) {
            Press::Refuse(_, Refusal::Clash(def)) => assert_eq!(def.title, "Command palette"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_design_clash_names_the_side_list() {
        let keymap = Keymap::defaults(Platform::Linux);
        let clash = design_clash(&keymap).expect("a clash");
        match clash.refused {
            Some((_, Refusal::Clash(def))) => assert_eq!(def.title, "Show or hide the side list"),
            other => panic!("{other:?}"),
        }
        assert_eq!(rows(&keymap, Group::Everywhere)[0].default_hint.as_deref(), Some("Ctrl K"));
    }

    #[test]
    fn free_keys_are_taken() {
        let keymap = Keymap::defaults(Platform::Linux);
        assert_eq!(press(&keymap, command::catalog::id::NEXT_WAITING, stroke("secondary-shift-j")), Press::Take(stroke("secondary-shift-j")));
    }
}
