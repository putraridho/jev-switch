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

    /// Whether this provider's CLI asks the host about tool requests in a `jev-code` session:
    /// the Claude Code CLIs about each one, Antigravity (over `agy acp`) through
    /// `session/request_permission`, Codex (over `app-server`) about whatever its sandbox and
    /// approval policy reserve for a person. Grok has no host approval protocol in its print
    /// mode, so an editor's Ask mode cannot gate what it does.
    pub fn asks_host_approvals(self) -> bool {
        matches!(self, Self::Claude | Self::Gemini | Self::DeepSeek | Self::Codex)
    }
}

/// Every provider, in the order `/providers` lists them. A display order only: no provider is
/// preferred over another; routing ranks models, never providers.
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
    fn every_provider_but_grok_asks_the_host_about_tool_requests() {
        let asking: Vec<ProviderId> = ALL_PROVIDERS.into_iter().filter(|p| p.asks_host_approvals()).collect();
        assert_eq!(asking, [ProviderId::Claude, ProviderId::DeepSeek, ProviderId::Codex, ProviderId::Gemini]);
    }
}
