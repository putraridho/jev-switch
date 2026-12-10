//! The shortcuts the Keyboard page lists.

/// One shortcut: its keys ("to" between a range) and what it does.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Shortcut {
    /// The keys, in order; `None` stands for "to".
    pub keys: &'static [Option<&'static str>],
    /// What it does.
    pub action: &'static str,
}

/// Single keys: only while the switch is on.
pub const SINGLE: [Shortcut; 4] = [
    Shortcut { keys: &[Some("R")], action: "Refresh every provider" },
    Shortcut { keys: &[Some(",")], action: "Open Settings" },
    Shortcut { keys: &[Some("?")], action: "Open this list" },
    Shortcut { keys: &[Some("1"), None, Some("5")], action: "Open Claude, Codex, DeepSeek, Antigravity, Grok" },
];

/// Always on.
pub const ALWAYS: [Shortcut; 4] = [
    Shortcut { keys: &[Some("Esc")], action: "Close, else go back" },
    Shortcut { keys: &[Some("Ctrl"), Some("+")], action: "Zoom in" },
    Shortcut { keys: &[Some("Ctrl"), Some("−")], action: "Zoom out" },
    Shortcut { keys: &[Some("Ctrl"), Some("0")], action: "Reset zoom" },
];

/// The switch's help line.
pub fn single_help(on: bool) -> &'static str {
    if on {
        "On. R, comma, ? and the digits work on their own."
    } else {
        "Off. Esc and the Ctrl shortcuts below still work."
    }
}
