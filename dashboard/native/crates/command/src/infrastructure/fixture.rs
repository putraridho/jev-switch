//! The design's palette samples ("Keyboard · palette"): what the two palette frames list,
//! drawn from the catalog's own commands and keys so the caps follow the keymap.

use std::rc::Rc;

use crate::application::palette::{Entry, Goal, Section};
use crate::domain::catalog::{find, id};
use crate::domain::keymap::Keymap;

/// An entry that does nothing when chosen (a sample row).
fn row(section: Section, title: &str, meta: &str) -> Entry {
    Entry {
        section,
        title: title.to_owned(),
        meta: meta.to_owned(),
        keys: Vec::new(),
        urgent: section == Section::Waiting,
        goal: Goal::Open(Rc::new(|_, _| {})),
        main: None,
    }
}

/// The catalog command `action`, under the design's `title` and with its `meta`.
fn command(keymap: &Keymap, action: &str, title: &str, meta: &str) -> Entry {
    let keys = find(action).map(|def| Entry::command(def, keymap).keys).unwrap_or_default();
    Entry { keys, ..row(Section::Commands, title, meta) }
}

/// The entries the design's palette frames list: the typed one (`rel`) when `query` has text,
/// else the empty one (Recent, then the first commands).
pub fn palette(keymap: &Keymap, query: &str) -> Vec<Entry> {
    if query.trim().is_empty() {
        return vec![
            row(Section::Waiting, "Add uninstall commands across product", "DeepSeek · asks you"),
            row(Section::Agents, "Review NEXT.md Phase 0 progress", "Claude · working 14m"),
            row(Section::Sessions, "Fix Safari scroll jump", "Session · today"),
            command(keymap, id::NEXT_WAITING, "Next agent waiting", ""),
            command(keymap, id::NEW_SESSION, "New session", ""),
            command(keymap, "chat_composer::ChooseModel", "Choose the model", "Now: auto"),
            command(keymap, "", "Orchestrate: turn off", "Now: on"),
            command(keymap, "", "Theme: switch to dark", ""),
            command(keymap, "", "Set up a provider", "/setup"),
            command(keymap, id::CHEATSHEET, "Keyboard shortcuts", ""),
        ];
    }
    vec![
        row(Section::Waiting, "Add uninstall commands across product", "DeepSeek · jev-router · asks: release as 1.41.0?"),
        row(Section::Agents, "Release latest main", "Claude · jev-router · working 4m"),
        row(Section::Sessions, "Release checklist for 1.47", "Yesterday · jev-switch"),
        row(Section::Sessions, "Why did release CI rerun twice?", "Mon · jev-switch"),
        command(keymap, id::REFRESH, "Refresh usage", "Usage"),
        command(keymap, "", "Release notes: open the changelog", "/changelog"),
        row(Section::Settings, "Reload MCP servers", "Settings › MCP servers"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::palette::{search, Mode};
    use crate::domain::platform::Platform;

    #[test]
    fn the_empty_sample_shows_three_recent_and_seven_commands() {
        let keymap = Keymap::defaults(Platform::Linux);
        let found = search(&palette(&keymap, ""), Mode::All, "");
        assert_eq!(found.entries.len(), 10);
    }

    #[test]
    fn the_typed_sample_groups_what_rel_matches() {
        let keymap = Keymap::defaults(Platform::Mac);
        let found = search(&palette(&keymap, "rel"), Mode::All, "rel");
        assert!(found.entries.len() >= 6);
    }
}
