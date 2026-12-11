//! The three systems the keys are drawn for.

/// The operating system, which decides how a key is written (⌘ or Ctrl) and which keys the
/// system keeps for itself.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Platform {
    /// macOS: ⌘ is the command key, ⌥ and ⌃ are drawn as symbols.
    Mac,
    /// Windows: Ctrl is the command key.
    Windows,
    /// Linux: Ctrl is the command key.
    Linux,
}

impl Platform {
    /// The system this build runs on.
    pub const fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::Mac
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else {
            Self::Linux
        }
    }

    /// The system named `text` ("mac", "windows", "linux"), in any case.
    pub fn parse(text: &str) -> Option<Self> {
        match text.to_ascii_lowercase().as_str() {
            "mac" | "macos" => Some(Self::Mac),
            "windows" | "win" => Some(Self::Windows),
            "linux" => Some(Self::Linux),
            _ => None,
        }
    }

    /// Whether keys are drawn as symbols and joined (⌘J) rather than spelled (Ctrl J).
    pub const fn is_mac(self) -> bool {
        matches!(self, Self::Mac)
    }

    /// The system's name as the cheatsheet says it ("Linux keys").
    pub const fn name(self) -> &'static str {
        match self {
            Self::Mac => "Mac",
            Self::Windows => "Windows",
            Self::Linux => "Linux",
        }
    }
}
