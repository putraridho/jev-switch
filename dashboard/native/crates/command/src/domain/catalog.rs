//! Every command Flashboard binds a key to, with its default keys: the one place a default
//! lives. Keys are written in GPUI's keymap shape; `secondary-` is Mod (⌘ on macOS, Ctrl
//! elsewhere), so one line fits all three systems.

/// The groups the cheatsheet and Settings › Keyboard sort commands into.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Group {
    /// Keys with a modifier that work on every screen, even while typing.
    Everywhere,
    /// Plain keys in the Agents rail and board.
    Lists,
    /// Plain keys on approval and question cards.
    Answering,
}

impl Group {
    /// Every group, in the order they are drawn.
    pub const ALL: [Self; 3] = [Self::Everywhere, Self::Lists, Self::Answering];

    /// The group's name.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Everywhere => "Everywhere",
            Self::Lists => "Lists",
            Self::Answering => "Answering",
        }
    }

    /// Where its keys work.
    pub const fn works(self) -> &'static str {
        match self {
            Self::Everywhere => "Work while you type",
            Self::Lists => "Agents rail and board",
            Self::Answering => "Approval and question cards",
        }
    }
}

/// One command: what it is called, which action GPUI runs and the keys it starts with.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Def {
    /// The GPUI action's name (`agents::NextWaiting`): what the keymap file calls it.
    pub action: &'static str,
    /// What it does, as the palette and the cheatsheet say it.
    pub title: &'static str,
    /// Its group.
    pub group: Group,
    /// The key context its keys live in (`Agents`); `None` is every screen.
    pub context: Option<&'static str>,
    /// The keys that always work.
    pub keys: &'static [&'static str],
    /// The keys on a Mac, when they differ.
    pub mac: Option<&'static [&'static str]>,
    /// Single keys (J beside ↓): the switch in Settings › Keyboard turns them off.
    pub singles: &'static [&'static str],
}

impl Def {
    /// The always-on keys on a Mac or elsewhere.
    pub const fn keys_for(&self, mac: bool) -> &'static [&'static str] {
        match (mac, self.mac) {
            (true, Some(keys)) => keys,
            _ => self.keys,
        }
    }

    /// Whether the palette lists it on a screen whose key contexts are `active`.
    pub fn on_screen(&self, active: &[&str]) -> bool {
        self.context.is_none_or(|context| active.contains(&context))
    }
}

/// The names of the commands other crates ask hints for.
pub mod id {
    /// Opens the command palette.
    pub const PALETTE: &str = "command::OpenPalette";
    /// Opens the palette on agents and sessions.
    pub const GO_TO: &str = "command::GoTo";
    /// Goes back through the agents and sessions seen last.
    pub const RECENT: &str = "command::Recent";
    /// Opens the cheatsheet.
    pub const CHEATSHEET: &str = "command::Cheatsheet";
    /// Opens the next agent waiting for you.
    pub const NEXT_WAITING: &str = "agents::NextWaiting";
    /// Opens the selected agent as the main chat.
    pub const OPEN_AS_MAIN: &str = "agents::OpenAsMain";
    /// Closes the peek.
    pub const CLOSE_PEEK: &str = "agents::ClosePeek";
    /// Allows a tool call once.
    pub const ALLOW: &str = "agents::Allow";
    /// Always allows a tool call like this.
    pub const ALLOW_ALWAYS: &str = "agents::AllowAlways";
    /// Denies a tool call.
    pub const DENY: &str = "agents::Deny";
    /// Presses the card's focused choice.
    pub const PRESS: &str = "agents::PressChoice";
    /// Moves to the next region.
    pub const NEXT_REGION: &str = "flashboard::NextRegion";
    /// Refreshes usage.
    pub const REFRESH: &str = "flashboard::RefreshUsage";
    /// Starts a new session in Chat.
    pub const NEW_SESSION: &str = "flashboard::NewSession";
    /// Goes to Settings.
    pub const SETTINGS: &str = "flashboard::GoSettings";
    /// Goes to Usage.
    pub const USAGE: &str = "flashboard::GoUsage";
    /// Goes to Chat.
    pub const CHAT: &str = "flashboard::GoChat";
    /// Goes to Agents.
    pub const AGENTS: &str = "flashboard::GoAgents";
    /// Focuses Settings' search.
    pub const SEARCH_SETTINGS: &str = "settings::FocusSearch";
}

/// The key context of the Agents screen.
pub const AGENTS: &str = "Agents";
/// The key context of an approval card in the Agents peek.
pub const APPROVAL_CARD: &str = "ApprovalCard";
/// The key context of Settings.
pub const SETTINGS: &str = "Settings";
/// The key context of Chat's approval card.
pub const CHAT_APPROVAL: &str = "ChatApproval";
/// The key context of Chat's MCP question card.
pub const CHAT_QUESTION: &str = "ChatQuestion";
/// The contexts in which a plain key is a letter being typed, not a shortcut.
pub const TYPING: [&str; 3] = ["WaffleField", "WaffleArea", "ReplyBox"];

const fn def(
    action: &'static str,
    title: &'static str,
    group: Group,
    context: Option<&'static str>,
    keys: &'static [&'static str],
    singles: &'static [&'static str],
) -> Def {
    Def { action, title, group, context, keys, mac: None, singles }
}

const E: Group = Group::Everywhere;
const L: Group = Group::Lists;
const A: Group = Group::Answering;

/// Every command, in the order the cheatsheet and the keymap page list them.
pub const CATALOG: &[Def] = &[
    def(id::PALETTE, "Command palette", E, None, &["secondary-k"], &[]),
    def(id::GO_TO, "Go to an agent or session", E, None, &["secondary-p"], &[]),
    def(id::NEXT_WAITING, "Next agent waiting for you", E, None, &["secondary-j"], &[]),
    def(id::RECENT, "Back to the previous agent or session", E, None, &["ctrl-tab"], &[]),
    def(id::NEW_SESSION, "New session", E, None, &["secondary-n"], &[]),
    def(id::USAGE, "Go to Usage", E, None, &["secondary-1"], &[]),
    def(id::CHAT, "Go to Chat", E, None, &["secondary-2"], &[]),
    def(id::AGENTS, "Go to Agents", E, None, &["secondary-3"], &[]),
    def(id::SETTINGS, "Go to Settings", E, None, &["secondary-,"], &[]),
    Def { mac: Some(&["secondary-["]), ..def("flashboard::Back", "Back", E, None, &["alt-left"], &[]) },
    Def { mac: Some(&["secondary-]"]), ..def("flashboard::Forward", "Forward", E, None, &["alt-right"], &[]) },
    def(id::SEARCH_SETTINGS, "Search settings", E, Some(SETTINGS), &["secondary-f"], &[]),
    def(id::NEXT_REGION, "Next region", E, None, &["f6"], &[]),
    def("flashboard::PreviousRegion", "Previous region", E, None, &["shift-f6"], &[]),
    def(id::CHEATSHEET, "Keyboard shortcuts", E, None, &["secondary-/"], &["?"]),
    def(id::REFRESH, "Refresh usage", E, None, &["secondary-r"], &["r"]),
    def("agents::SelectNext", "Next in the list", L, Some(AGENTS), &["down"], &["j"]),
    def("agents::SelectPrevious", "Previous in the list", L, Some(AGENTS), &["up"], &["k"]),
    def("agents::SelectFirst", "First in the list", L, Some(AGENTS), &["home"], &["g"]),
    def("agents::SelectLast", "Last in the list", L, Some(AGENTS), &["end"], &["shift-g"]),
    def("agents::Confirm", "Open", L, Some(AGENTS), &["enter"], &["l"]),
    def(id::OPEN_AS_MAIN, "Open as main", L, Some(AGENTS), &["secondary-enter"], &[]),
    def(id::CLOSE_PEEK, "Close the peek", L, Some(AGENTS), &["escape"], &["h"]),
    def(id::ALLOW, "Allow once", A, Some(APPROVAL_CARD), &[], &["1"]),
    def(id::ALLOW_ALWAYS, "Always allow this command", A, Some(APPROVAL_CARD), &[], &["2"]),
    def(id::DENY, "Deny", A, Some(APPROVAL_CARD), &["escape"], &["3"]),
    def(id::PRESS, "Press the card's focused choice", A, Some(APPROVAL_CARD), &["enter"], &[]),
    def("chat_approval::AllowOnce", "Chat: allow once", A, Some(CHAT_APPROVAL), &["enter"], &["1"]),
    def("chat_approval::Deny", "Chat: deny", A, Some(CHAT_APPROVAL), &["escape"], &["3"]),
    def("chat_approval::Decline", "Chat: decline the question", A, Some(CHAT_QUESTION), &["enter"], &[]),
    def("chat_approval::Cancel", "Chat: cancel the question", A, Some(CHAT_QUESTION), &["escape"], &[]),
];

/// The command GPUI action `action` runs.
pub fn find(action: &str) -> Option<&'static Def> {
    CATALOG.iter().find(|def| def.action == action)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_is_listed_once() {
        for (i, def) in CATALOG.iter().enumerate() {
            assert!(CATALOG[i + 1..].iter().all(|other| other.action != def.action), "{} twice", def.action);
        }
    }

    #[test]
    fn everywhere_commands_keep_a_modifier_or_are_a_function_key() {
        for def in CATALOG.iter().filter(|def| def.group == Group::Everywhere) {
            for key in def.keys.iter().chain(def.mac.into_iter().flatten()) {
                let stroke = crate::domain::stroke::Stroke::parse(key).expect("a stroke");
                assert!(stroke.has_modifier() || stroke.key.starts_with('f'), "{} has {key}", def.action);
            }
        }
    }

    #[test]
    fn the_keys_hints_ask_for_are_in_the_catalog() {
        for name in [id::PALETTE, id::GO_TO, id::NEXT_WAITING, id::OPEN_AS_MAIN, id::ALLOW, id::DENY, id::REFRESH, id::SETTINGS, id::USAGE, id::CHAT, id::AGENTS] {
            assert!(find(name).is_some(), "{name}");
        }
    }
}
