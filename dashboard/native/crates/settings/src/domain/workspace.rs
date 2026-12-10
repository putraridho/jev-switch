//! The Workspace pages' shared list + detail pattern: what Chat's folder holds (its MCP
//! servers, skills and permission rules), which item's details are open and where they show at
//! each width, the filter, and the folder line ("~/src/jev-switch"). Pure.

use std::sync::Arc;

use waffle::fluid::Class;

use super::mcp::Server;
use super::page::Page;
use super::permissions::Rule;
use super::skills::Skill;
use super::status::Health;
use super::summary::Summary;

/// Everything the Workspace pages list, read in one go.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Catalog {
    /// The MCP servers.
    pub servers: Vec<Server>,
    /// The skills.
    pub skills: Vec<Skill>,
    /// The permission rules.
    pub rules: Vec<Rule>,
}

/// Where paths are written from: the user's home and Chat's folder, both absolute.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Places {
    /// The home folder ("/home/ridho").
    pub home: Arc<str>,
    /// Chat's folder ("/home/ridho/src/jev-switch").
    pub folder: Arc<str>,
}

impl Places {
    /// The folder as the scope line writes it ("~/src/jev-switch").
    pub fn folder_line(&self) -> String {
        super::folder::tilde(&self.folder, Some(&self.home))
    }
}

/// An item of a Workspace list.
pub trait Listed {
    /// What names it on its page; stays the same across reloads.
    fn key(&self) -> &str;

    /// Whether it matches what the filter field holds (already lower case, not empty).
    fn matches(&self, needle: &str) -> bool;
}

/// Whether `hay` holds `needle` (lower case) ignoring ASCII case, without allocating.
pub fn holds(hay: &str, needle: &str) -> bool {
    let (hay, needle) = (hay.as_bytes(), needle.as_bytes());
    needle.is_empty() || hay.windows(needle.len()).any(|w| w.iter().zip(needle).all(|(a, b)| a.to_ascii_lowercase() == *b))
}

/// The filter field's text as items match it: trimmed, lower case; `None` when empty.
pub fn needle(text: &str) -> Option<String> {
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_lowercase())
}

/// A segment of a list's filter: its word and how many items it keeps ("Needs you 2").
pub fn segment(word: &str, count: usize) -> String {
    format!("{word} {count}")
}

/// Where an item's details show.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Placement {
    /// Beside the list (wide+).
    Inline,
    /// In a drawer over the page, from the right (medium and wide).
    Drawer,
    /// As a page drilled into (compact).
    Page,
}

impl Placement {
    /// The placement at a width class.
    pub fn at(class: Class) -> Self {
        match class {
            Class::WidePlus => Self::Inline,
            Class::Medium | Class::Wide => Self::Drawer,
            Class::Compact => Self::Page,
        }
    }
}

/// What the details side holds when it shows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Side {
    /// The first item (wide+ opens on it).
    First,
    /// That item.
    Item(Arc<str>),
    /// That server's sign-in.
    SignIn(Arc<str>),
    /// The add form.
    Add,
    /// Nothing: closed.
    Nothing,
}

/// What a details side shows, resolved.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Shown {
    /// An item's details.
    Item(Arc<str>),
    /// A server's sign-in.
    SignIn(Arc<str>),
    /// The add form.
    Add,
}

/// One page's list: the filter segment, and which details are open.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ListState {
    /// What the side holds.
    pub side: Side,
    /// The drawer or drilled-in page is open (below wide+).
    pub open: bool,
    /// The filter segment chosen.
    pub filter: usize,
}

impl Default for ListState {
    fn default() -> Self {
        Self { side: Side::First, open: false, filter: 0 }
    }
}

impl ListState {
    /// Opens `side`.
    pub fn show(&mut self, side: Side) {
        self.side = side;
        self.open = true;
    }

    /// Closes the details: the drawer or page closes; beside the list, the side empties.
    pub fn close(&mut self, placement: Placement) {
        self.open = false;
        if placement == Placement::Inline {
            self.side = Side::Nothing;
        }
    }

    /// What shows at `placement`, given the first item's key and whether `key` still exists.
    pub fn shown(&self, placement: Placement, first: Option<&Arc<str>>, exists: impl Fn(&str) -> bool) -> Option<Shown> {
        if placement != Placement::Inline && !self.open {
            return None;
        }
        match &self.side {
            Side::First => first.map(|key| Shown::Item(Arc::clone(key))),
            Side::Item(key) if exists(key) => Some(Shown::Item(Arc::clone(key))),
            Side::Item(_) => first.filter(|_| placement == Placement::Inline).map(|key| Shown::Item(Arc::clone(key))),
            Side::SignIn(key) if exists(key) => Some(Shown::SignIn(Arc::clone(key))),
            Side::SignIn(_) | Side::Nothing => None,
            Side::Add => Some(Shown::Add),
        }
    }
}

/// The key `shown` has selected in the list, if any.
pub fn selected(shown: Option<&Shown>) -> Option<&str> {
    match shown {
        Some(Shown::Item(key) | Shown::SignIn(key)) => Some(key),
        Some(Shown::Add) | None => None,
    }
}

/// The groups of `items` in `order`, each with the items `keep` admits; groups left empty
/// are dropped.
pub fn grouped<'a, T, G: Copy + Eq>(items: &'a [T], order: &[G], group: impl Fn(&T) -> G, keep: impl Fn(&T) -> bool) -> Vec<(G, Vec<&'a T>)> {
    order
        .iter()
        .filter_map(|&g| {
            let rows: Vec<&T> = items.iter().filter(|item| group(item) == g && keep(item)).collect();
            (!rows.is_empty()).then_some((g, rows))
        })
        .collect()
}

/// The add form's title on `page` (shorter for the drilled-in page at compact).
pub fn add_title(page: Page, compact: bool) -> &'static str {
    match (page, compact) {
        (Page::Mcp, _) => "Add an MCP server",
        (Page::Skills, _) => "Add a skill",
        (Page::Permissions, false) => "New rule for this project",
        (_, true) => "New rule",
        (_, false) => "Add",
    }
}

/// What a nav item shows at its right for a Workspace page: an optional mark, then a count.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NavMeta {
    /// A mark before the count (a failed server).
    pub mark: Option<Health>,
    /// How many items.
    pub count: usize,
}

impl Catalog {
    /// The nav meta of a Workspace page; `None` for the others.
    pub fn nav_meta(&self, page: Page) -> Option<NavMeta> {
        Some(match page {
            Page::Mcp => NavMeta { mark: super::mcp::worst(&self.servers), count: self.servers.len() },
            Page::Skills => NavMeta { mark: None, count: self.skills.len() },
            Page::Permissions => NavMeta { mark: None, count: self.rules.len() },
            _ => return None,
        })
    }

    /// The compact index's summary of a Workspace page; `None` for the others.
    pub fn summary(&self, page: Page) -> Option<Summary> {
        match page {
            Page::Mcp => Some(super::mcp::summary(&self.servers)),
            Page::Skills => Some(super::skills::summary(&self.skills)),
            Page::Permissions => Some(super::permissions::summary(&self.rules)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holds_ignores_case_without_allocating() {
        assert!(holds("GitHub", "hub"));
        assert!(holds("anything", ""));
        assert!(!holds("git", "github"));
        assert_eq!(needle("  Git "), Some("git".into()));
        assert_eq!(needle("   "), None);
    }

    #[test]
    fn wide_plus_opens_on_the_first_item_and_closing_empties_the_side() {
        let first: Arc<str> = "github".into();
        let mut state = ListState::default();
        let all = |_: &str| true;
        assert_eq!(state.shown(Placement::Inline, Some(&first), all), Some(Shown::Item(first.clone())));
        assert_eq!(state.shown(Placement::Drawer, Some(&first), all), None);
        state.show(Side::Item("linear".into()));
        assert_eq!(state.shown(Placement::Drawer, Some(&first), all), Some(Shown::Item("linear".into())));
        state.close(Placement::Drawer);
        assert_eq!(state.shown(Placement::Drawer, Some(&first), all), None);
        assert_eq!(state.shown(Placement::Inline, Some(&first), all), Some(Shown::Item("linear".into())));
        state.close(Placement::Inline);
        assert_eq!(state.shown(Placement::Inline, Some(&first), all), None);
    }

    #[test]
    fn a_removed_item_falls_back_to_the_first_beside_the_list_only() {
        let first: Arc<str> = "github".into();
        let mut state = ListState::default();
        state.show(Side::Item("gone".into()));
        let none = |key: &str| key != "gone";
        assert_eq!(state.shown(Placement::Inline, Some(&first), none), Some(Shown::Item(first.clone())));
        assert_eq!(state.shown(Placement::Drawer, Some(&first), none), None);
        assert_eq!(selected(Some(&Shown::Add)), None);
    }

    #[test]
    fn grouping_keeps_order_and_drops_empty_groups() {
        let items = [(1, "a"), (2, "b"), (1, "c")];
        let groups = grouped(&items, &[2, 3, 1], |i| i.0, |i| i.1 != "c");
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].0, 2);
        assert_eq!(groups[1].1.len(), 1);
        assert_eq!(placement_classes(), [Placement::Page, Placement::Drawer, Placement::Drawer, Placement::Inline]);
    }

    fn placement_classes() -> [Placement; 4] {
        [Class::Compact, Class::Medium, Class::Wide, Class::WidePlus].map(Placement::at)
    }
}
