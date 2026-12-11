//! The palette's search: one list of entries (commands, agents, sessions, settings), a query
//! that narrows it, and the rows the view draws. Pure; the app supplies the entries and what
//! choosing one does.

use std::ops::Range;
use std::rc::Rc;

use crate::domain::catalog::{Def, CATALOG};
use crate::domain::keymap::Keymap;
use crate::domain::stroke::Stroke;

/// The groups of the palette's list, in the order they are drawn.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Section {
    /// Opened last (the empty query's first group).
    Recent,
    /// Agents that wait for you.
    Waiting,
    /// The other agents.
    Agents,
    /// Chat's sessions.
    Sessions,
    /// Commands.
    Commands,
    /// Settings pages.
    Settings,
}

impl Section {
    /// The heading.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Recent => "Recent",
            Self::Waiting => "Waiting for you",
            Self::Agents => "Agents",
            Self::Sessions => "Sessions",
            Self::Commands => "Commands",
            Self::Settings => "Settings",
        }
    }

    /// The glyph before a row.
    pub const fn glyph(self) -> &'static str {
        match self {
            Self::Recent | Self::Waiting => "◆",
            Self::Agents => "●",
            Self::Sessions => "○",
            Self::Commands => "›",
            Self::Settings => "⚙",
        }
    }

    /// Whether the section holds agents and sessions (what `@` and Mod P narrow to).
    const fn is_place(self) -> bool {
        matches!(self, Self::Recent | Self::Waiting | Self::Agents | Self::Sessions)
    }
}

/// What an entry does that is not a command: opens an agent, a session or a Settings page.
pub type Opener = Rc<dyn Fn(&mut gpui::Window, &mut gpui::App)>;

/// What choosing an entry does.
#[derive(Clone)]
pub enum Goal {
    /// Runs a GPUI action on whatever is focused.
    Action(&'static str),
    /// Anything else the app knows how to do (open an agent, a session, a Settings page).
    Open(Opener),
}

/// One row of the palette.
#[derive(Clone)]
pub struct Entry {
    /// The group it sorts under.
    pub section: Section,
    /// Its name.
    pub title: String,
    /// What else to say (the provider and folder, the screen).
    pub meta: String,
    /// The key it has (empty when it has none), drawn as caps.
    pub keys: Vec<Stroke>,
    /// Whether it waits on you (drawn in the decide colour).
    pub urgent: bool,
    /// What choosing it does.
    pub goal: Goal,
    /// What Mod Enter does instead (open an agent as the main chat), when that differs.
    pub main: Option<Goal>,
}

impl Entry {
    /// The entry for catalog command `def`, with the key it has in `keymap`.
    pub fn command(def: &Def, keymap: &Keymap) -> Self {
        Self {
            section: Section::Commands,
            title: def.title.to_owned(),
            meta: def.context.map_or_else(String::new, |context| context.to_owned()),
            keys: keymap.of(def.action).find(|b| !b.single).or_else(|| keymap.of(def.action).next()).map(|b| b.stroke.clone()).into_iter().collect(),
            urgent: false,
            goal: Goal::Action(def.action),
            main: None,
        }
    }
}

/// Every catalog command that works on a screen with key contexts `active`, as entries.
pub fn commands(keymap: &Keymap, active: &[&str]) -> Vec<Entry> {
    CATALOG.iter().filter(|def| def.on_screen(active)).map(|def| Entry::command(def, keymap)).collect()
}

/// What the palette lists.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Mode {
    /// Everything.
    #[default]
    All,
    /// Commands and settings only (`>`).
    Commands,
    /// Agents and sessions only (`@`, and Mod P).
    Places,
}

impl Mode {
    /// The mode a query asks for with its first character, and the query without it.
    pub fn of(start: Self, query: &str) -> (Self, &str) {
        match query.chars().next() {
            Some('>') => (Self::Commands, &query[1..]),
            Some('@') => (Self::Places, &query[1..]),
            _ => (start, query),
        }
    }

    fn lists(self, section: Section) -> bool {
        match self {
            Self::All => true,
            Self::Commands => !section.is_place(),
            Self::Places => section.is_place(),
        }
    }
}

/// A row to draw.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Row {
    /// A group's heading.
    Heading(Section),
    /// An entry (by place in the list given) and the part of its title the query matched.
    Item {
        /// The entry's index.
        entry: usize,
        /// The matched part of the title, in bytes.
        matched: Option<Range<usize>>,
    },
}

/// The rows for a query, and how many entries they hold.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Results {
    /// Headings and entries, in drawing order.
    pub rows: Vec<Row>,
    /// The entries among them, in drawing order (the arrows move over these).
    pub entries: Vec<usize>,
}

/// How many entries the empty query shows under Recent.
const RECENT: usize = 3;
/// How many commands the empty query shows.
const FIRST_COMMANDS: usize = 7;

/// The entries and headings for `query` over `entries`, narrowed by `mode` (and by a leading
/// `>` or `@` in the query).
pub fn search(entries: &[Entry], start: Mode, query: &str) -> Results {
    let (mode, query) = Mode::of(start, query);
    let query = query.trim();
    let mut results = Results::default();
    if query.is_empty() {
        let places = |e: &Entry| e.section.is_place();
        if mode != Mode::Commands {
            let recent: Vec<usize> = (0..entries.len()).filter(|&i| places(&entries[i])).take(RECENT).collect();
            push(&mut results, Section::Recent, recent.into_iter().map(|i| (i, None)));
        }
        if mode != Mode::Places {
            let commands = (0..entries.len()).filter(|&i| entries[i].section == Section::Commands).take(FIRST_COMMANDS);
            push(&mut results, Section::Commands, commands.map(|i| (i, None)));
        }
        return results;
    }
    let needle = query.to_lowercase();
    for section in [Section::Waiting, Section::Agents, Section::Sessions, Section::Commands, Section::Settings] {
        if !mode.lists(section) {
            continue;
        }
        let mut hits: Vec<(i32, usize, Option<Range<usize>>)> = (0..entries.len())
            .filter(|&i| entries[i].section == section)
            .filter_map(|i| score(&entries[i], &needle).map(|(score, matched)| (score, i, matched)))
            .collect();
        hits.sort_by_key(|&(score, i, _)| (std::cmp::Reverse(score), i));
        push(&mut results, section, hits.into_iter().map(|(_, i, matched)| (i, matched)));
    }
    results
}

fn push(results: &mut Results, section: Section, items: impl Iterator<Item = (usize, Option<Range<usize>>)>) {
    let start = results.rows.len();
    results.rows.push(Row::Heading(section));
    for (entry, matched) in items {
        results.rows.push(Row::Item { entry, matched });
        results.entries.push(entry);
    }
    if results.rows.len() == start + 1 {
        results.rows.pop();
    }
}

/// How well `needle` (lower case) matches an entry, and where in the title; `None` when it
/// does not. A title that starts with it beats one that has a word starting with it, which
/// beats one that contains it; the meta line matches last.
fn score(entry: &Entry, needle: &str) -> Option<(i32, Option<Range<usize>>)> {
    let title = entry.title.to_lowercase();
    if title.len() == entry.title.len() {
        if let Some(at) = title.find(needle) {
            let word_start = at == 0 || !title[..at].chars().next_back().is_some_and(char::is_alphanumeric);
            let score = match (at, word_start) {
                (0, _) => 300,
                (_, true) => 200,
                _ => 100,
            };
            return Some((score - i32::try_from(at).unwrap_or(0), Some(at..at + needle.len())));
        }
    }
    let both = format!("{title} {}", entry.meta.to_lowercase());
    needle.split_whitespace().all(|word| both.contains(word)).then_some((50, None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::platform::Platform;

    fn entry(section: Section, title: &str, meta: &str) -> Entry {
        Entry { section, title: title.to_owned(), meta: meta.to_owned(), keys: Vec::new(), urgent: false, goal: Goal::Action("x"), main: None }
    }

    fn sample() -> Vec<Entry> {
        vec![
            entry(Section::Waiting, "Add uninstall commands across product", "DeepSeek · jev-router · asks: release as 1.41.0?"),
            entry(Section::Agents, "Release latest main", "Claude · jev-router"),
            entry(Section::Sessions, "Release checklist for 1.47", "Yesterday"),
            entry(Section::Sessions, "Why did release CI rerun twice?", "Mon"),
            entry(Section::Commands, "Refresh usage", "Usage"),
            entry(Section::Commands, "Release notes: open the changelog", "/changelog"),
            entry(Section::Settings, "Reload MCP servers", "Settings › MCP servers"),
        ]
    }

    #[test]
    fn a_query_groups_what_matches_in_the_palettes_order() {
        let found = search(&sample(), Mode::All, "rel");
        let headings: Vec<Section> = found.rows.iter().filter_map(|r| if let Row::Heading(s) = r { Some(*s) } else { None }).collect();
        assert_eq!(headings, [Section::Waiting, Section::Agents, Section::Sessions, Section::Commands, Section::Settings]);
        assert_eq!(found.entries.len(), 6, "the waiting one matches through its meta line");
    }

    #[test]
    fn a_title_that_starts_with_the_query_comes_before_one_that_contains_it() {
        let found = search(&sample(), Mode::All, "release");
        let sessions: Vec<usize> = found.entries.iter().copied().filter(|&i| sample()[i].section == Section::Sessions).collect();
        assert_eq!(sessions, [2, 3], "Release checklist first, then Why did release");
        assert!(matches!(&found.rows[3], Row::Item { matched: Some(m), .. } if *m == (0..7)));
    }

    #[test]
    fn the_empty_query_shows_recent_places_and_the_first_commands() {
        let found = search(&sample(), Mode::All, "");
        assert_eq!(found.rows.first(), Some(&Row::Heading(Section::Recent)));
        assert_eq!(found.entries, [0, 1, 2, 4, 5]);
    }

    #[test]
    fn greater_than_narrows_to_commands_and_at_to_places() {
        let commands = search(&sample(), Mode::All, ">rel");
        assert!(commands.entries.iter().all(|&i| !sample()[i].section.is_place()));
        let places = search(&sample(), Mode::All, "@rel");
        assert!(places.entries.iter().all(|&i| sample()[i].section.is_place()));
        assert_eq!(search(&sample(), Mode::Places, "rel"), places, "Mod P starts in that mode");
    }

    #[test]
    fn nothing_matching_leaves_no_rows() {
        assert_eq!(search(&sample(), Mode::All, "zzz"), Results::default());
    }

    #[test]
    fn every_command_of_a_screen_is_in_the_palette() {
        let keymap = Keymap::defaults(Platform::Linux);
        let listed = commands(&keymap, &["Agents", "ApprovalCard", "Settings", "ChatApproval", "ChatQuestion", "UsageScreen", "WaffleMenu", "Chat", "ChangesSheet", "ChatMedia", "ChatPreview", "ChatMenu", "ChatContext", "Terminal", "SidePreview", "SideFiles", "MergeSheet", "RewindBar"]);
        assert_eq!(listed.len(), CATALOG.len(), "every action is reachable from the palette");
        let on_usage = commands(&keymap, &[]);
        assert!(on_usage.len() < CATALOG.len() && on_usage.iter().all(|e| matches!(e.goal, Goal::Action(_))));
    }
}
