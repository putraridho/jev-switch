//! The pane's commands as GPUI actions. Their default keys live in `flashboard-command`'s
//! catalog: the pane's own keys everywhere, the rest only inside the pane (context
//! [`CONTEXT`]) or one of its tabs ([`PREVIEW`], [`FILES`]), where they win over the app's.

#[allow(clippy::disallowed_types, missing_docs)]
mod actions {
    use gpui::actions;

    actions!(sidepane, [TogglePane, OpenPreview, OpenFiles, GoToFile, Save, CloseTab, AddLines, FocusAddress, Reload, HandBack]);
}
pub use actions::*;

/// The key context the pane sets while it is on screen.
pub const CONTEXT: &str = "SidePane";
/// The key context of the Preview tab.
pub const PREVIEW: &str = "SidePreview";
/// The key context of the Files tab.
pub const FILES: &str = "SideFiles";
