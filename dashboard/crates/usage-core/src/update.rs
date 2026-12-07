//! Pure Flashboard release-update types and semver ordering.
//!
//! No strings cross IPC: versions are `(major, minor, patch)` numbers.

use serde::{Deserialize, Serialize};

/// A parsed `major.minor.patch` version number.
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct Semver {
    /// Major version component.
    pub major: u16,
    /// Minor version component.
    pub minor: u16,
    /// Patch version component.
    pub patch: u16,
}

impl Semver {
    /// Parses a `major.minor.patch` version (ignoring any leading `v` or prerelease suffix).
    pub fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim().trim_start_matches('v');
        let core = trimmed.split(['-', '+']).next()?;
        let mut parts = core.split('.');
        let major = parts.next()?.parse::<u16>().ok()?;
        let minor = parts.next()?.parse::<u16>().ok()?;
        let patch = parts.next()?.parse::<u16>().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            major,
            minor,
            patch,
        })
    }
}

/// Result of checking GitHub for a newer `flashboard-v*` release (IPC view).
#[derive(Copy, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct UpdateInfo {
    /// Currently running Flashboard version.
    pub current: Semver,
    /// Newest published Flashboard version.
    pub latest: Semver,
    /// Whether `latest` is strictly newer than `current`.
    pub available: bool,
    /// Whether a verified release package for this platform is available to install.
    pub can_install: bool,
}

/// Outcome of attempting to download and install a Flashboard update (IPC view).
#[derive(Copy, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct UpdateResult {
    /// Whether an update was installed or staged.
    pub updated: bool,
    /// Version installed or currently running.
    pub version: Semver,
    /// Whether the user should restart Flashboard to run the new version.
    pub restart_required: bool,
}

/// True when `latest` is strictly newer than `current`.
pub fn is_newer(current: &str, latest: &str) -> bool {
    match (Semver::parse(current), Semver::parse(latest)) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_ordering_works() {
        assert!(is_newer("0.1.0", "0.1.1"));
        assert!(is_newer("0.1.0", "0.2.0"));
        assert!(is_newer("0.9.9", "1.0.0"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.2.0", "0.1.9"));
        assert!(!is_newer("0.1.0", "not-a-version"));
    }
}
