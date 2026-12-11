//! What the cheatsheet lists: the commands of the screen you are on first, then the ones that
//! work everywhere, in the keys the person has now.

use crate::domain::catalog::{id, Group, CATALOG};
use crate::domain::keymap::Keymap;
use crate::domain::stroke::Stroke;

/// One line of the cheatsheet: what it does and the keys.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Line {
    /// What the command does.
    pub title: &'static str,
    /// Its keys that always work.
    pub keys: Vec<Stroke>,
    /// Its single keys ("or J"), which the switch turns off.
    pub singles: Vec<Stroke>,
    /// A word in place of keys ("type").
    pub word: Option<&'static str>,
}

/// A titled block of lines.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Block {
    /// The heading ("This screen · Agents").
    pub title: String,
    /// The lines, in the catalog's order.
    pub lines: Vec<Line>,
}

/// Commands the sheet shows as one line ("Next, previous"): the actions, in order, and the
/// line's words.
const MERGED: &[(&[&str], &str)] = &[
    (&["agents::SelectNext", "agents::SelectPrevious"], "Next, previous"),
    (&["agents::SelectFirst", "agents::SelectLast"], "First, last"),
    (&[id::USAGE, id::CHAT, id::AGENTS], "Usage, Chat, Agents"),
    (&["flashboard::Back", "flashboard::Forward"], "Back, forward"),
    (&[id::NEXT_REGION, "flashboard::PreviousRegion"], "Next, previous region"),
    (&["chat_preview::Previous", "chat_preview::Next"], "Previous, next in the set"),
    (&["chat_preview::SeekBack", "chat_preview::SeekForward"], "Back, forward 5 seconds"),
    (&["chat_preview::ZoomIn", "chat_preview::ZoomOut", "chat_preview::ZoomFit"], "Zoom in, out, fit (image, PDF)"),
];

/// Keys that are not commands (a text field's, a menu's), so they are listed but not
/// remapped: a block's heading, then its lines.
const FIXED: &[(&str, &[Fixed])] = &[
    ("Composer", &[Fixed { title: "Send, new line", keys: &["enter", "shift-enter"], word: None }]),
    (
        "Pickers and menus",
        &[Fixed { title: "Filter", keys: &[], word: Some("type") }, Fixed { title: "Move, choose, close", keys: &["up", "down", "enter", "escape"], word: None }],
    ),
];

/// One fixed line: what it does and its keys (or a word in their place).
struct Fixed {
    title: &'static str,
    keys: &'static [&'static str],
    word: Option<&'static str>,
}

/// The line for the commands `actions` together: their keys, then their single keys.
fn merged(keymap: &Keymap, actions: &[&str], title: &'static str) -> Option<Line> {
    let (mut keys, mut singles) = (Vec::new(), Vec::new());
    for action in actions {
        for binding in keymap.of(action) {
            if binding.single {
                singles.push(binding.stroke.clone());
            } else {
                keys.push(binding.stroke.clone());
            }
        }
    }
    (!keys.is_empty() || !singles.is_empty()).then_some(Line { title, keys, singles, word: None })
}

/// The blocks for a screen with key contexts `active` called `screen`, keeping the lines whose
/// title holds `filter` (any case).
pub fn blocks(keymap: &Keymap, active: &[&str], screen: &str, filter: &str) -> Vec<Block> {
    let filter = filter.trim().to_lowercase();
    let wanted = |title: &str| filter.is_empty() || title.to_lowercase().contains(&filter);
    let mut here = Vec::new();
    let mut everywhere = Vec::new();
    for group in Group::ALL {
        let mut lines: Vec<Line> = Vec::new();
        for def in CATALOG.iter().filter(|def| def.group == group && def.on_screen(active)) {
            // The first action of a merged line draws it; the others are inside it.
            if let Some((actions, title)) = MERGED.iter().find(|(actions, _)| actions.contains(&def.action)) {
                if actions[0] == def.action && wanted(title) {
                    lines.extend(merged(keymap, actions, title));
                }
                continue;
            }
            if wanted(def.title) {
                lines.extend(merged(keymap, &[def.action], def.title));
            }
        }
        if lines.is_empty() {
            continue;
        }
        let title = match group {
            Group::Lists => format!("This screen · {screen}"),
            other => other.title().to_owned(),
        };
        let block = Block { title, lines };
        if group == Group::Everywhere {
            everywhere.push(block);
        } else {
            here.push(block);
        }
    }
    here.extend(everywhere);
    for (title, lines) in FIXED {
        let lines: Vec<Line> = lines
            .iter()
            .filter(|line| wanted(line.title))
            .map(|line| Line { title: line.title, keys: line.keys.iter().filter_map(|k| Stroke::parse(k).ok()).collect(), singles: Vec::new(), word: line.word })
            .collect();
        if lines.is_empty() {
            continue;
        }
        // The group's own commands and its fixed keys are one block.
        match here.iter_mut().find(|block| block.title == *title) {
            Some(block) => block.lines.splice(0..0, lines).for_each(drop),
            None => here.push(Block { title: (*title).to_owned(), lines }),
        }
    }
    here
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::platform::Platform;

    #[test]
    fn this_screens_keys_come_before_everywhere() {
        let keymap = Keymap::defaults(Platform::Linux);
        let titles: Vec<String> = blocks(&keymap, &["Agents", "ApprovalCard"], "Agents", "").into_iter().map(|b| b.title).collect();
        assert_eq!(titles, ["This screen · Agents", "Answering", "Everywhere", "Composer", "Pickers and menus"]);
    }

    #[test]
    fn a_groups_commands_and_its_fixed_keys_share_one_block() {
        let keymap = Keymap::defaults(Platform::Linux);
        let blocks = blocks(&keymap, &["Chat"], "Chat", "");
        assert_eq!(blocks.iter().filter(|b| b.title == "Composer").count(), 1);
        let composer = blocks.iter().find(|b| b.title == "Composer").expect("a composer block");
        assert_eq!(composer.lines[0].title, "Send, new line");
        assert!(composer.lines.len() > 1, "the composer's commands follow");
    }

    #[test]
    fn another_screens_keys_are_left_out() {
        let keymap = Keymap::defaults(Platform::Linux);
        let all: Vec<&str> = blocks(&keymap, &[], "Usage", "").iter().flat_map(|b| b.lines.iter().map(|l| l.title)).collect();
        assert!(!all.contains(&"Next, previous"));
        assert!(all.contains(&"Command palette"));
    }

    #[test]
    fn the_filter_keeps_lines_by_their_title() {
        let keymap = Keymap::defaults(Platform::Linux);
        let found = blocks(&keymap, &["Agents"], "Agents", "PALETTE");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].lines.len(), 1);
        assert_eq!(found[0].lines[0].keys[0].inline(Platform::Linux), "Ctrl K");
    }

    #[test]
    fn single_keys_are_kept_apart() {
        let keymap = Keymap::defaults(Platform::Linux);
        let lists = &blocks(&keymap, &["Agents"], "Agents", "next, previous")[0].lines[0];
        assert_eq!(lists.keys.len(), 2);
        assert_eq!(lists.singles[0].text(), "j");
    }
}
