//! The pages, how they map onto the views that draw them, and the sidebar that leads to them
//! (pure: sizes and words, no GPUI).
//!
//! "Flashboard · Dashboard" (December 2026) puts the pages in a side panel, the way dashboards
//! do, in place of the header's pills: the app mark and name on top, Usage, Chat and Agents as
//! labelled rows, each provider with its busiest window, and Settings at the foot. From a
//! wide window (900 px) the panel stands open beside the page, 196 px, and its toggle folds it
//! to a 52 px strip of icons. Under 900 the strip is all there is room for, and its toggle
//! opens the panel as a drawer over the page instead.

/// A page of the app.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Page {
    /// Plan usage per provider.
    Usage,
    /// The current chat, with the agents rail and the peek.
    Chat,
    /// The overview board of every agent.
    Agents,
    /// Settings.
    Settings,
}

impl Page {
    /// Every page, in the panel's order (Settings sits apart, at the foot).
    pub const ALL: [Self; 4] = [Self::Usage, Self::Chat, Self::Agents, Self::Settings];

    /// The rows at the top of the panel; Settings has its own at the foot.
    pub const MAIN: [Self; 3] = [Self::Usage, Self::Chat, Self::Agents];

    /// The row's label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Usage => "Usage",
            Self::Chat => "Chat",
            Self::Agents => "Agents",
            Self::Settings => "Settings",
        }
    }
}

/// Which view draws the window's body. Agents is the agents monitor (its board, or its rail
/// and peek once an agent is opened there); Chat is the conversation.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Section {
    /// Usage.
    Usage,
    /// The agents monitor: its board, or its rail and peek.
    #[default]
    Monitor,
    /// Settings.
    Settings,
    /// Chat: the conversation.
    Chat,
}

impl Section {
    /// The view that draws `page`.
    pub fn of(page: Page) -> Self {
        match page {
            Page::Usage => Self::Usage,
            Page::Chat => Self::Chat,
            Page::Agents => Self::Monitor,
            Page::Settings => Self::Settings,
        }
    }

    /// The row to light; the monitor lights Agents whether it shows its board or not.
    pub fn active(self, _board: bool) -> Page {
        match self {
            Self::Usage => Page::Usage,
            Self::Settings => Page::Settings,
            Self::Chat => Page::Chat,
            Self::Monitor => Page::Agents,
        }
    }
}

/// The open panel's width.
pub const PANEL: f32 = 196.0;
/// The folded strip's width.
pub const STRIP: f32 = 52.0;
/// The panel's width as a drawer over the page (windows under [`PANEL_FROM`]).
pub const DRAWER: f32 = 240.0;
/// From this window width the panel can stand open beside the page.
pub const PANEL_FROM: f32 = 900.0;

/// How the sidebar is drawn now.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Shape {
    /// The full panel beside the page.
    Open,
    /// The strip of icons beside the page.
    Strip,
    /// The strip beside the page, and the full panel open over it as a drawer.
    Drawer,
}

impl Shape {
    /// The width it takes beside the page (a drawer lies over the page and takes none).
    pub fn width(self) -> f32 {
        match self {
            Self::Open => PANEL,
            Self::Strip | Self::Drawer => STRIP,
        }
    }
}

/// The sidebar's state: whether you folded it on a wide window, and whether its drawer is open
/// on a narrow one. Neither outlives the window.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Sidebar {
    /// Folded to the strip on a wide window.
    pub folded: bool,
    /// The drawer is open on a narrow window.
    pub drawer: bool,
}

impl Sidebar {
    /// Its shape in a window `width` design px wide.
    pub fn shape(self, width: f32) -> Shape {
        match (width >= PANEL_FROM, self.folded, self.drawer) {
            (true, false, _) => Shape::Open,
            (true, true, _) | (false, _, false) => Shape::Strip,
            (false, _, true) => Shape::Drawer,
        }
    }

    /// The toggle (and its key): folds or opens the panel on a wide window, opens or closes the
    /// drawer on a narrow one.
    pub fn toggle(&mut self, width: f32) {
        if width >= PANEL_FROM {
            self.folded = !self.folded;
            self.drawer = false;
        } else {
            self.drawer = !self.drawer;
        }
    }

    /// Closes the drawer (a page was picked in it, or the scrim was clicked).
    pub fn close_drawer(&mut self) {
        self.drawer = false;
    }
}

/// The toggle's tooltip: what pressing it does, and its key.
pub fn toggle_tip(shape: Shape, key: Option<&str>) -> String {
    let words = match shape {
        Shape::Open | Shape::Drawer => "Hide sidebar",
        Shape::Strip => "Show sidebar",
    };
    match key {
        Some(key) => format!("{words}  {key}"),
        None => words.to_owned(),
    }
}

/// The count on the Agents row: how many agents wait for you, none when no one does.
pub fn waiting_count(waiting: usize) -> Option<String> {
    (waiting > 0).then(|| waiting.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_lights_its_own_row() {
        for page in Page::ALL {
            assert_eq!(Section::of(page).active(page == Page::Agents), page);
        }
    }

    #[test]
    fn the_panel_stands_open_from_a_wide_window_and_folds_to_the_strip_under_it() {
        let side = Sidebar::default();
        assert_eq!([side.shape(899.0), side.shape(900.0), side.shape(1440.0)], [Shape::Strip, Shape::Open, Shape::Open]);
        assert_eq!([Shape::Open.width(), Shape::Strip.width(), Shape::Drawer.width()], [196.0, 52.0, 52.0]);
    }

    #[test]
    fn the_toggle_folds_a_wide_panel_and_opens_a_narrow_drawer() {
        let mut side = Sidebar::default();
        side.toggle(1440.0);
        assert_eq!(side.shape(1440.0), Shape::Strip);
        side.toggle(1440.0);
        assert_eq!(side.shape(1440.0), Shape::Open);
        side.toggle(720.0);
        assert_eq!(side.shape(720.0), Shape::Drawer);
        side.close_drawer();
        assert_eq!(side.shape(720.0), Shape::Strip);
    }

    #[test]
    fn a_folded_panel_stays_folded_and_a_drawer_closes_when_the_window_widens() {
        let mut side = Sidebar::default();
        side.toggle(1440.0);
        assert_eq!(side.shape(720.0), Shape::Strip, "narrow is the strip either way");
        assert_eq!(side.shape(1440.0), Shape::Strip, "folded until you open it");
        let mut side = Sidebar::default();
        side.toggle(720.0);
        side.toggle(1440.0);
        assert!(!side.drawer, "the toggle on a wide window closes the drawer too");
    }

    #[test]
    fn the_tip_says_what_the_toggle_does_and_its_key() {
        assert_eq!(toggle_tip(Shape::Open, Some("Ctrl Alt \\")), "Hide sidebar  Ctrl Alt \\");
        assert_eq!(toggle_tip(Shape::Strip, None), "Show sidebar");
        assert_eq!(toggle_tip(Shape::Drawer, None), "Hide sidebar");
    }

    #[test]
    fn the_agents_row_counts_who_waits() {
        assert_eq!(waiting_count(0), None);
        assert_eq!(waiting_count(2).as_deref(), Some("2"));
    }
}
