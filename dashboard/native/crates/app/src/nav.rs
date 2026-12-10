//! The header's nav: the four pages and how they map onto the views that draw them.

/// A page of the app, one per nav pill.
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
    /// The pills, left to right.
    pub const ALL: [Self; 4] = [Self::Usage, Self::Chat, Self::Agents, Self::Settings];

    /// The pill's label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Usage => "Usage",
            Self::Chat => "Chat",
            Self::Agents => "Agents",
            Self::Settings => "Settings",
        }
    }
}

/// Which view draws the window's body. Chat and Agents are both the agents monitor (its rail
/// and peek, or its board), so the monitor alone says which of the two is showing.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Section {
    /// Usage.
    Usage,
    /// The agents monitor: Chat or Agents.
    #[default]
    Monitor,
    /// Settings.
    Settings,
}

impl Section {
    /// The view that draws `page`.
    pub fn of(page: Page) -> Self {
        match page {
            Page::Usage => Self::Usage,
            Page::Chat | Page::Agents => Self::Monitor,
            Page::Settings => Self::Settings,
        }
    }

    /// The pill to light, given whether the monitor shows its board.
    pub fn active(self, board: bool) -> Page {
        match self {
            Self::Usage => Page::Usage,
            Self::Settings => Page::Settings,
            Self::Monitor if board => Page::Agents,
            Self::Monitor => Page::Chat,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_lights_its_own_pill() {
        for page in Page::ALL {
            assert_eq!(Section::of(page).active(page == Page::Agents), page);
        }
    }
}
