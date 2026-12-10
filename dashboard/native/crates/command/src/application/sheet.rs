//! What the cheatsheet lists: the commands of the screen you are on first, then the ones that
//! work everywhere, in the keys the person has now.

use crate::domain::catalog::{Group, CATALOG};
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
}

/// A titled block of lines.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Block {
    /// The heading ("This screen · Agents").
    pub title: String,
    /// The lines, in the catalog's order.
    pub lines: Vec<Line>,
}

/// The blocks for a screen with key contexts `active` called `screen`, keeping the lines whose
/// title holds `filter` (any case).
pub fn blocks(keymap: &Keymap, active: &[&str], screen: &str, filter: &str) -> Vec<Block> {
    let filter = filter.trim().to_lowercase();
    let mut here = Vec::new();
    let mut everywhere = Vec::new();
    for group in Group::ALL {
        let lines: Vec<Line> = CATALOG
            .iter()
            .filter(|def| def.group == group && def.on_screen(active))
            .filter(|def| filter.is_empty() || def.title.to_lowercase().contains(&filter))
            .filter_map(|def| {
                let (singles, keys): (Vec<_>, Vec<_>) = keymap.of(def.action).partition(|b| b.single);
                let keys: Vec<Stroke> = keys.into_iter().map(|b| b.stroke.clone()).collect();
                let singles: Vec<Stroke> = singles.into_iter().map(|b| b.stroke.clone()).collect();
                (!keys.is_empty() || !singles.is_empty()).then_some(Line { title: def.title, keys, singles })
            })
            .collect();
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
        assert_eq!(titles, ["This screen · Agents", "Answering", "Everywhere"]);
    }

    #[test]
    fn another_screens_keys_are_left_out() {
        let keymap = Keymap::defaults(Platform::Linux);
        let all: Vec<&str> = blocks(&keymap, &[], "Usage", "").iter().flat_map(|b| b.lines.iter().map(|l| l.title)).collect();
        assert!(!all.contains(&"Next in the list"));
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
        let lists = &blocks(&keymap, &["Agents"], "Agents", "next in")[0].lines[0];
        assert_eq!(lists.keys.len(), 1);
        assert_eq!(lists.singles[0].text(), "j");
    }
}
