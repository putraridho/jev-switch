//! Pure Turnout sessions domain: session summaries, grouped rails, folder switcher and narrow switcher.

use turnout_kit::Status;

/// One session row in the left Sessions sidebar (`SessionRow`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionSummary {
    /// Stable session identifier or file path.
    pub id: String,
    /// Session headline.
    pub title: String,
    /// Relative or short timestamp (`now`, `2m`, `Tue`).
    pub time: String,
    /// Optional status/activity subtitle (`Step 47 of 120`, `Wants to run a command`).
    pub note: String,
    /// Status indicator dot state.
    pub status: Status,
    /// Currently open session.
    pub selected: bool,
    /// Whether this session belongs to the active working folder.
    pub in_folder: bool,
}

/// Group of session rows (`None` for the top active/today group, `Some("Yesterday")` for dated groups).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionGroup {
    /// Optional section label above the group.
    pub label: Option<String>,
    /// Rows belonging to this group.
    pub rows: Vec<SessionSummary>,
}

/// Active working folder displayed at the bottom of the Sessions rail (`FolderSwitch`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderInfo {
    /// Short folder basename (`parser`).
    pub name: String,
    /// Display path (`~/proj/parser`).
    pub path: String,
}

impl FolderInfo {
    /// Builds `FolderInfo` from a display path, extracting the trailing directory segment as `name`.
    pub fn from_display_path(path: &str) -> Self {
        let trimmed = path.trim_end_matches(['/', '\\']);
        let name = trimmed
            .rsplit(['/', '\\'])
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or("workspace");
        Self { name: name.to_owned(), path: path.to_owned() }
    }
}

/// Complete left `SessionsPane` state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionsSidebar {
    /// Header count/status metadata (`2 active`, `6`).
    pub meta: String,
    /// Grouped session rows.
    pub groups: Vec<SessionGroup>,
    /// Working folder switcher at the bottom of the rail.
    pub folder: FolderInfo,
}

/// Compact session switcher pill drawn in the titlebar at narrow widths (`1.4 · Narrow window · 720`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NarrowSwitcher {
    /// Active session title.
    pub title: String,
    /// Active session status dot.
    pub status: Status,
    /// Trailing attention summary (`1 needs you`).
    pub count: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_info_extracts_basename() {
        let info = FolderInfo::from_display_path("~/proj/parser/");
        assert_eq!(info.name, "parser");
        assert_eq!(info.path, "~/proj/parser/");
    }
}
