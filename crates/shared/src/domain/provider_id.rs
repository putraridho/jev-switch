//! Provider identities and their stable names; this module performs no IO.

use std::str::FromStr;

/// Which service answers a turn. Several ids can share one CLI (DeepSeek runs `dsh`, or the
/// `claude` CLI pointed at another API when `dsh` is not installed), so this is not the same
/// as the binary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ProviderId {
    Claude,
    DeepSeek,
    Codex,
    Gemini,
    Grok,
}

impl ProviderId {
    /// Stable lowercase name used in logs, env vars and config.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::DeepSeek => "deepseek",
            Self::Codex => "codex",
            Self::Gemini => "antigravity",
            Self::Grok => "grok",
        }
    }

    /// Whether this provider's CLI adapter has a real-CLI verified row: a full turn has
    /// been recorded against the real CLI, so the router may auto-select it by default.
    /// The others are beta: automatic routing picks them only once `JEV_BETA_PROVIDERS` opts
    /// them in, while a pin or a `JEV_CHAINS` list reaches them regardless.
    pub fn verification(self) -> Verification {
        match self {
            Self::Claude | Self::Codex => Verification::Verified,
            Self::DeepSeek | Self::Gemini | Self::Grok => Verification::Beta,
        }
    }

    /// Whether this provider's CLI asks the host about tool requests in a `jev-code` session:
    /// the Claude Code CLIs about each one, Codex (over `app-server`) about whatever its
    /// sandbox and approval policy reserve for a person. The others have no host approval
    /// protocol here, so an editor's Ask mode cannot gate what they do.
    pub fn asks_host_approvals(self) -> bool {
        matches!(self, Self::Claude | Self::DeepSeek | Self::Codex)
    }
}

/// Whether a provider may be auto-selected by default. A provider stays beta until a
/// full turn has been recorded against its real CLI; nothing is auto-routed to an
/// unverified adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verification {
    /// A real-CLI turn has been recorded; the router may auto-select it.
    Verified,
    /// Not yet verified against the real CLI; `JEV_BETA_PROVIDERS`, a pin or a chain list opts it in.
    Beta,
}

/// Every provider, in the order `/providers` lists them.
pub const ALL_PROVIDERS: [ProviderId; 5] =
    [ProviderId::Claude, ProviderId::DeepSeek, ProviderId::Codex, ProviderId::Gemini, ProviderId::Grok];

impl std::fmt::Display for ProviderId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ProviderId {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "claude" => Ok(Self::Claude),
            "deepseek" => Ok(Self::DeepSeek),
            "codex" => Ok(Self::Codex),
            "antigravity" | "agy" | "gemini" => Ok(Self::Gemini),
            "grok" => Ok(Self::Grok),
            other => Err(format!("unknown provider `{other}` (claude, deepseek, codex, antigravity, grok)")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_claude_code_clis_and_codex_ask_the_host_about_tool_requests() {
        let asking: Vec<ProviderId> = ALL_PROVIDERS.into_iter().filter(|p| p.asks_host_approvals()).collect();
        assert_eq!(asking, [ProviderId::Claude, ProviderId::DeepSeek, ProviderId::Codex]);
    }
}
