//! The pages, their groups, and the 5 × 5 dot glyph each one is drawn with.

/// A group in the nav.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Group {
    /// Providers, Limits & alerts.
    Usage,
    /// Appearance, Startup & tray, Keyboard, Phone.
    App,
    /// The tools of Chat's folder: MCP servers, Skills, Permissions.
    Workspace,
    /// Diagnostics.
    About,
}

impl Group {
    /// The groups, in the nav's order.
    pub const ALL: [Self; 4] = [Self::Usage, Self::App, Self::Workspace, Self::About];

    /// Its heading.
    pub fn name(self) -> &'static str {
        match self {
            Self::Usage => "Usage",
            Self::App => "App",
            Self::Workspace => "Workspace",
            Self::About => "About",
        }
    }

    /// Its pages.
    pub fn pages(self) -> &'static [Page] {
        match self {
            Self::Usage => &[Page::Providers, Page::Limits],
            Self::App => &[Page::Appearance, Page::Startup, Page::Keyboard, Page::Phone],
            Self::Workspace => &[Page::Mcp, Page::Skills, Page::Permissions],
            Self::About => &[Page::Diagnostics],
        }
    }

    /// Its settings belong to Chat's folder, which the nav names under the heading.
    pub fn scoped(self) -> bool {
        self == Self::Workspace
    }
}

/// A Settings page.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Page {
    /// Which providers Usage shows.
    Providers,
    /// The marks and the notifications.
    Limits,
    /// Theme, zoom and clock.
    Appearance,
    /// Start at login and the tray.
    Startup,
    /// The shortcuts.
    Keyboard,
    /// Answering waiting agents from a paired phone.
    Phone,
    /// The folder's MCP servers.
    Mcp,
    /// The folder's skills.
    Skills,
    /// The folder's permission rules.
    Permissions,
    /// Version, sources, this system.
    Diagnostics,
}

impl Page {
    /// Every page, in the nav's order.
    pub const ALL: [Self; 10] = [
        Self::Providers,
        Self::Limits,
        Self::Appearance,
        Self::Startup,
        Self::Keyboard,
        Self::Phone,
        Self::Mcp,
        Self::Skills,
        Self::Permissions,
        Self::Diagnostics,
    ];

    /// Its title.
    pub fn title(self) -> &'static str {
        match self {
            Self::Providers => "Providers",
            Self::Limits => "Limits & alerts",
            Self::Appearance => "Appearance",
            Self::Startup => "Startup & tray",
            Self::Keyboard => "Keyboard",
            Self::Phone => "Phone",
            Self::Mcp => "MCP servers",
            Self::Skills => "Skills",
            Self::Permissions => "Permissions",
            Self::Diagnostics => "Diagnostics",
        }
    }

    /// Its first word, lower case, to name it on the command line ("limits").
    pub fn slug(self) -> String {
        self.title().split_whitespace().next().unwrap_or_default().to_ascii_lowercase()
    }

    /// The page `slug` names.
    pub fn parse(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|page| page.slug().eq_ignore_ascii_case(slug))
    }

    /// Beside its title in the condensed head a scrolled page keeps: "in Usage".
    pub fn where_line(self) -> String {
        format!("in {}", self.group().name())
    }

    /// The line under the title.
    pub fn purpose(self) -> &'static str {
        match self {
            Self::Providers => "Which providers Usage shows, and how Flashboard reads them.",
            Self::Limits => "Where meters change colour, and when Flashboard tells you.",
            Self::Appearance => "Theme, size and how times are written.",
            Self::Startup => "Whether Flashboard starts with you and where it waits.",
            Self::Keyboard => "Every shortcut. Press Enter on one to change it.",
            Self::Phone => "Answer agents that wait for you from your phone, on your own network.",
            Self::Mcp => "Tools the agents in Chat can use in this folder.",
            Self::Skills => "Instructions the agents can pick up when a task fits.",
            Self::Permissions => "What the agents may do without asking first.",
            Self::Diagnostics => "Version, data sources and what this system supports.",
        }
    }

    /// Its group.
    pub fn group(self) -> Group {
        match Group::ALL.into_iter().find(|group| group.pages().contains(&self)) {
            Some(group) => group,
            None => Group::About,
        }
    }

    /// Its glyph: five rows of five dots, a set bit a full dot.
    pub fn glyph(self) -> Glyph {
        Glyph(match self {
            Self::Providers => [0b11011, 0b11011, 0b00000, 0b11011, 0b11011],
            Self::Limits => [0b00010, 0b00010, 0b11111, 0b00000, 0b11100],
            Self::Appearance => [0b01110, 0b11001, 0b11001, 0b11001, 0b01110],
            Self::Startup => [0b00100, 0b10101, 0b10001, 0b10001, 0b01110],
            Self::Keyboard => [0b00000, 0b10101, 0b00000, 0b11111, 0b00000],
            Self::Phone => [0b01110, 0b01010, 0b01010, 0b01110, 0b01110],
            Self::Mcp => [0b01010, 0b01010, 0b11111, 0b01110, 0b00100],
            Self::Skills => [0b00100, 0b01110, 0b11111, 0b01110, 0b00100],
            Self::Permissions => [0b11111, 0b10001, 0b10001, 0b01010, 0b00100],
            Self::Diagnostics => [0b00000, 0b00100, 0b10101, 0b01010, 0b00000],
        })
    }
}

/// A 5 × 5 dot glyph; row 0 is the top, bit 4 the left column.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Glyph(pub [u8; 5]);

impl Glyph {
    /// Whether the dot at column `x`, row `y` is full.
    pub fn full(self, x: usize, y: usize) -> bool {
        x < 5 && y < 5 && self.0[y] & (1 << (4 - x)) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_sits_in_exactly_one_group_in_nav_order() {
        let listed: Vec<Page> = Group::ALL.iter().flat_map(|g| g.pages().iter().copied()).collect();
        assert_eq!(listed, Page::ALL);
        assert_eq!(Page::Skills.group(), Group::Workspace);
        assert!(Group::Workspace.scoped() && !Group::App.scoped());
        assert_eq!(Page::Limits.where_line(), "in Usage");
    }

    #[test]
    fn glyph_bits_read_left_to_right() {
        let g = Page::Limits.glyph();
        assert!(g.full(3, 0) && !g.full(4, 0) && g.full(0, 2) && !g.full(5, 0));
    }
}
