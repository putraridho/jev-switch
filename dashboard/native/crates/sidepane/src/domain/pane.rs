//! The pane itself: which tab shows and how wide it is.

/// The pane's two tabs.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub enum Tab {
    /// The app the session is building, in a browser.
    #[default]
    Preview,
    /// The session's folder and an editor.
    Files,
}

impl Tab {
    /// Both tabs, in the order the tab bar shows them.
    pub const ALL: [Tab; 2] = [Tab::Preview, Tab::Files];
}

/// What a tab key does to the pane: shows the pane on that tab, or hides it when that tab
/// already shows and has the keyboard.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Toggle {
    /// Show the pane on this tab and move the keyboard there.
    Show(Tab),
    /// Hide the pane and give the conversation the keyboard back.
    Hide,
}

/// The pane's answer to its show-or-hide key: open on the tab last shown, hide when it is open
/// and has the keyboard, else move the keyboard into it.
pub fn toggle(open: bool, focused: bool, last: Tab) -> Toggle {
    if open && focused {
        Toggle::Hide
    } else {
        Toggle::Show(last)
    }
}

/// The answer to a tab's own key (Preview, Files): always shows that tab.
pub fn open_tab(tab: Tab) -> Toggle {
    Toggle::Show(tab)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pane_key_opens_on_the_last_tab_and_hides_only_with_the_keyboard() {
        assert_eq!(toggle(false, false, Tab::Files), Toggle::Show(Tab::Files));
        assert_eq!(toggle(true, false, Tab::Preview), Toggle::Show(Tab::Preview));
        assert_eq!(toggle(true, true, Tab::Preview), Toggle::Hide);
        assert_eq!(open_tab(Tab::Files), Toggle::Show(Tab::Files));
    }
}
