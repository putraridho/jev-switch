//! The composer, pure: what its main button is (Send, Stop, or Stop and Queue while a turn
//! runs), what Enter does, what the empty box says, and the words on its toolbar.

use std::borrow::Cow;

use jev_usage_core::ipc::ProviderKey;

use super::layout::Toolbar;
use super::outcomes::name;

/// What the agent is doing, as the composer sees it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Activity {
    /// Nothing running: a message sends now.
    #[default]
    Ready,
    /// A new session's agent is starting: the box waits, dimmed.
    Starting,
    /// A turn is running on this provider: a message queues, Esc stops the turn.
    Working(ProviderKey),
}

/// The composer's main button (or buttons).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    /// Send: ink when there is something to send, else greyed.
    Send {
        /// Something to send, nothing blocking it.
        ready: bool,
    },
    /// Stop the running turn (the box is empty).
    Stop,
    /// Stop, and Queue the message for after the running turn.
    Queue,
}

impl Action {
    /// The button for `activity`, with or without a message (text or attachments), and
    /// whether an attachment blocks sending.
    pub fn of(activity: Activity, message: bool, blocked: bool) -> Self {
        match activity {
            Activity::Ready => Self::Send { ready: message && !blocked },
            Activity::Starting => Self::Send { ready: false },
            Activity::Working(_) if message && !blocked => Self::Queue,
            Activity::Working(_) => Self::Stop,
        }
    }

    /// Enter sends (or queues) the message.
    pub fn enter_sends(self) -> bool {
        matches!(self, Self::Send { ready: true } | Self::Queue)
    }
}

impl Activity {
    /// A turn is running: Esc stops it.
    pub fn busy(self) -> bool {
        matches!(self, Self::Working(_))
    }
}

/// ↑ in an empty box (no text, nothing attached) brings your last message back to edit.
pub fn recalls(blank: bool, attachments: bool) -> bool {
    blank && !attachments
}

/// Ctrl C stops the live turn, as in a terminal, unless some text is selected (then it copies).
pub fn ctrl_c_stops(activity: Activity, selection: bool) -> bool {
    activity.busy() && !selection
}

/// Whether the keyboard goes to the box at a draw: when the screen asked for it (the app
/// opened, a session was started or opened), unless something on the screen takes keys of its
/// own (the merge sheet, the rewind bar, an approval, a question, a drawer or a menu). So what
/// you type after opening the app, New or Ctrl N lands in the box.
pub fn keys_to_box(asked: bool, held_elsewhere: bool) -> bool {
    asked && !held_elsewhere
}

/// The empty box's words while nothing runs, where there is room for the drop hint.
pub const PLACEHOLDER: &str = "Ask, edit or run checks. Drop or paste files to attach.";
/// The empty box's words where there is no room for the drop hint (compact, two-row toolbar).
pub const PLACEHOLDER_SHORT: &str = "Ask, edit or run checks…";
/// The empty box's words where the menus and the meter are on, with room for them.
pub const PLACEHOLDER_MENUS: &str = "Ask, edit or run checks. Type / for commands, @ to mention.";
/// The drop hint on the two-row toolbar's second row.
pub const DROP_HINT: &str = "Drop or paste files";
/// The main button's labels.
pub const SEND: &str = "Send";
/// Stops the running turn.
pub const STOP: &str = "Stop";
/// Queues the message after the running turn.
pub const QUEUE: &str = "Queue";
/// Enter's key hint.
pub const ENTER: &str = "↵";
/// Escape's key hint.
pub const ESC: &str = "Esc";
/// The model chip's label.
pub const MODEL: &str = "Model";
/// The model chip's value when the router chooses.
pub const AUTO: &str = "Auto";
/// The Orchestrate switch's label.
pub const ORCHESTRATE: &str = "Orchestrate";
/// The attach button's accessible name.
pub const ATTACH: &str = "Attach files";
/// The compact toolbar's menu of Model and Orchestrate, as its accessible name.
pub const MORE: &str = "Model and Orchestrate";
/// Stop's accessible name where it is only an icon.
pub const STOP_ICON: &str = "Stop (Esc)";

/// The empty box's words while a new session's agent starts.
pub const STARTING: &str = "Starting the agent…";

/// The empty box's words while a turn runs: "Claude is working. You can write the next
/// message."
pub fn busy_placeholder(provider: ProviderKey) -> String {
    format!("{} is working. You can write the next message.", name(provider))
}

/// What the empty box says when the command and @ menus are on: they take the drop hint's
/// place where there is room for it.
pub fn placeholder_menus(activity: Activity, toolbar: Toolbar) -> Cow<'static, str> {
    match placeholder(activity, toolbar) {
        Cow::Borrowed(PLACEHOLDER) => Cow::Borrowed(PLACEHOLDER_MENUS),
        other => other,
    }
}

/// What the empty box says.
pub fn placeholder(activity: Activity, toolbar: Toolbar) -> Cow<'static, str> {
    match activity {
        Activity::Starting => Cow::Borrowed(STARTING),
        Activity::Working(provider) => Cow::Owned(busy_placeholder(provider)),
        Activity::Ready if matches!(toolbar, Toolbar::Menu | Toolbar::Wrap) => Cow::Borrowed(PLACEHOLDER_SHORT),
        Activity::Ready => Cow::Borrowed(PLACEHOLDER),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_button_follows_the_turn_and_the_draft() {
        assert_eq!(Action::of(Activity::Ready, false, false), Action::Send { ready: false });
        assert_eq!(Action::of(Activity::Ready, true, false), Action::Send { ready: true });
        assert_eq!(Action::of(Activity::Ready, true, true), Action::Send { ready: false });
        assert_eq!(Action::of(Activity::Starting, true, false), Action::Send { ready: false });
        assert_eq!(Action::of(Activity::Working(ProviderKey::Claude), false, false), Action::Stop);
        assert_eq!(Action::of(Activity::Working(ProviderKey::Claude), true, false), Action::Queue);
        assert!(Action::Queue.enter_sends());
        assert!(!Action::Stop.enter_sends());
        assert!(!Action::Send { ready: false }.enter_sends());
    }

    #[test]
    fn the_keyboard_goes_to_the_box_when_a_session_opens_unless_held_elsewhere() {
        assert!(keys_to_box(true, false), "the app opened, or New, or Ctrl N");
        assert!(!keys_to_box(true, true), "the merge sheet or a question keeps its keys");
        assert!(!keys_to_box(false, false), "nothing asked: the keyboard stays where it is");
    }

    #[test]
    fn up_recalls_only_in_an_empty_box_and_ctrl_c_stops_only_a_live_turn_with_nothing_selected() {
        assert!(recalls(true, false));
        assert!(!recalls(false, false));
        assert!(!recalls(true, true));
        let live = Activity::Working(ProviderKey::Claude);
        assert!(ctrl_c_stops(live, false));
        assert!(!ctrl_c_stops(live, true));
        assert!(!ctrl_c_stops(Activity::Ready, false));
        assert!(!ctrl_c_stops(Activity::Starting, false));
    }

    #[test]
    fn with_the_menus_on_the_box_says_how_to_open_them() {
        assert_eq!(placeholder_menus(Activity::Ready, Toolbar::Full), PLACEHOLDER_MENUS);
        assert_eq!(placeholder_menus(Activity::Ready, Toolbar::Menu), PLACEHOLDER_SHORT);
        assert_eq!(placeholder_menus(Activity::Starting, Toolbar::Full), STARTING);
    }

    #[test]
    fn the_empty_box_says_what_happens() {
        assert_eq!(placeholder(Activity::Ready, Toolbar::Full), PLACEHOLDER);
        assert_eq!(placeholder(Activity::Ready, Toolbar::Wrap), PLACEHOLDER_SHORT);
        assert_eq!(placeholder(Activity::Ready, Toolbar::Menu), PLACEHOLDER_SHORT);
        assert_eq!(placeholder(Activity::Starting, Toolbar::Full), "Starting the agent…");
        assert_eq!(placeholder(Activity::Working(ProviderKey::Codex), Toolbar::Menu), "Codex is working. You can write the next message.");
    }
}
