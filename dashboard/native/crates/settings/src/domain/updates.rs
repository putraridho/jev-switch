//! The Updates row of About: where a check stands, the sentence under the label and the one
//! button, and the History row's size. Pure; the screen only places them.

use changes::domain::words::grouped;

use crate::application::updates::{Found, HistorySize, Installed};

/// Where the update stands.
#[derive(Clone, Debug, Eq, PartialEq, Default)]
pub enum Phase {
    /// Nothing was asked yet.
    #[default]
    Idle,
    /// A check is under way.
    Checking,
    /// The newest release is installed; the check ended at `at_ms`.
    UpToDate {
        /// When the check ended.
        at_ms: u64,
    },
    /// A newer release exists.
    Available {
        /// Its version.
        version: String,
        /// Whether Flashboard can install it itself.
        can_install: bool,
    },
    /// The newer release is downloading and being put in place.
    Installing {
        /// Its version.
        version: String,
    },
    /// The newer release is in place.
    Installed {
        /// Its version.
        version: String,
        /// Whether to restart to use it.
        restart: bool,
    },
    /// The check or the install failed.
    Failed,
}

/// What the button does.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Act {
    /// Asks for a newer release.
    Check,
    /// Installs the one found.
    Install,
}

/// The one button.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Button {
    /// Its words.
    pub label: String,
    /// What it does when pressed.
    pub act: Act,
    /// Whether it can be pressed now.
    pub enabled: bool,
}

/// How the sentence under "Updates" reads.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tone {
    /// Plain help text.
    Plain,
    /// Good news, with the ✓ chip.
    Good,
    /// Bad news, with the ✗ chip.
    Bad,
}

/// The sentence under "Updates" and how it reads.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Line {
    /// The words.
    pub text: String,
    /// The look.
    pub tone: Tone,
}

/// The line when nothing is going on (and what search matches).
pub const IDLE_HELP: &str = "Check for a newer Flashboard release and install it.";
/// The line for any failure.
pub const FAILED_LINE: &str = "Could not reach GitHub or verify the download.";
/// The Updates row's label.
pub const LABEL: &str = "Updates";
/// The automatic check's label.
pub const AUTO_LABEL: &str = "Check for updates automatically";
/// The automatic check's line, whichever way it is set.
pub const AUTO_HELP: &str = "Checks once after startup for a newer Flashboard release. Off by default.";
/// The History row's label.
pub const HISTORY_LABEL: &str = "History";
/// The History row's line.
pub const HISTORY_HELP: &str = "Kept on this computer only.";

impl Phase {
    /// What a finished check says about the phase: the newest release, or a newer one.
    pub fn found(found: Found, at_ms: u64) -> Self {
        match found {
            Found::Newest => Self::UpToDate { at_ms },
            Found::Newer { version, can_install } => Self::Available { version, can_install },
        }
    }

    /// What a finished install says about the phase.
    pub fn installed(done: Installed) -> Self {
        Self::Installed { version: done.version, restart: done.restart }
    }

    /// The sentence under the label. `checked` is "today 9:12 AM" (or how long ago) for an
    /// up-to-date phase.
    pub fn line(&self, checked: &str) -> Line {
        let plain = |text: String| Line { text, tone: Tone::Plain };
        match self {
            Self::Idle | Self::Checking | Self::Installing { .. } => plain(IDLE_HELP.to_owned()),
            Self::UpToDate { .. } => Line { text: format!("Up to date · checked {checked}"), tone: Tone::Good },
            Self::Available { version, .. } => plain(format!("Version {version} is available.")),
            Self::Installed { version, restart: true } => plain(format!("Updated to {version}. Restart Flashboard to use it.")),
            Self::Installed { version, restart: false } => plain(format!("Updated to {version}.")),
            Self::Failed => Line { text: FAILED_LINE.to_owned(), tone: Tone::Bad },
        }
    }

    /// The button: "Check now", then "Install 0.6.0" once a release is found that can be
    /// installed, and the busy words while it works.
    pub fn button(&self) -> Button {
        match self {
            Self::Checking => Button { label: "Checking…".to_owned(), act: Act::Check, enabled: false },
            Self::Installing { version } => Button { label: format!("Installing {version}…"), act: Act::Install, enabled: false },
            Self::Available { version, can_install: true } => Button { label: format!("Install {version}"), act: Act::Install, enabled: true },
            _ => Button { label: "Check now".to_owned(), act: Act::Check, enabled: true },
        }
    }

    /// Whether a check or an install is under way (a press would start a second one).
    pub fn busy(&self) -> bool {
        matches!(self, Self::Checking | Self::Installing { .. })
    }
}

/// "840 B", "1.2 kB", "2.4 MB", "13 MB": a size in decimal units, one decimal under ten.
pub fn bytes(n: u64) -> String {
    if n < 1_000 {
        return format!("{n} B");
    }
    let mut value = n as f64 / 1_000.0;
    let mut units = ["kB", "MB", "GB"].into_iter();
    let mut unit = units.next().unwrap_or("kB");
    while value >= 1_000.0 {
        match units.next() {
            Some(next) => (value, unit) = (value / 1_000.0, next),
            None => break,
        }
    }
    if value < 10.0 {
        format!("{value:.1} {unit}")
    } else {
        format!("{value:.0} {unit}")
    }
}

/// "2.4 MB · 18,240 samples".
pub fn history(size: HistorySize) -> String {
    let noun = if size.samples == 1 { "sample" } else { "samples" };
    format!("{} · {} {noun}", bytes(size.bytes), grouped(size.samples))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_button_follows_the_phase() {
        assert_eq!(Phase::Idle.button().label, "Check now");
        assert!(Phase::Idle.button().enabled);
        assert!(!Phase::Checking.button().enabled);
        let found = Phase::found(Found::Newer { version: "0.6.0".into(), can_install: true }, 0);
        assert_eq!(found.button(), Button { label: "Install 0.6.0".into(), act: Act::Install, enabled: true });
        let by_hand = Phase::found(Found::Newer { version: "0.6.0".into(), can_install: false }, 0);
        assert_eq!(by_hand.button().act, Act::Check, "a release it cannot install is only reported");
        assert_eq!(Phase::Installing { version: "0.6.0".into() }.button().label, "Installing 0.6.0…");
        assert!(Phase::Installing { version: "0.6.0".into() }.busy());
    }

    #[test]
    fn the_line_says_what_happened() {
        let up = Phase::found(Found::Newest, 5).line("today 9:12 AM");
        assert_eq!((up.text.as_str(), up.tone), ("Up to date · checked today 9:12 AM", Tone::Good));
        assert_eq!(Phase::Failed.line("").tone, Tone::Bad);
        assert_eq!(Phase::installed(Installed { version: "0.6.0".into(), restart: true }).line("").text, "Updated to 0.6.0. Restart Flashboard to use it.");
        assert_eq!(Phase::installed(Installed { version: "0.6.0".into(), restart: false }).line("").text, "Updated to 0.6.0.");
        assert_eq!(Phase::Idle.line("").text, IDLE_HELP);
    }

    #[test]
    fn sizes_read_in_decimal_units() {
        assert_eq!(bytes(0), "0 B");
        assert_eq!(bytes(840), "840 B");
        assert_eq!(bytes(1_200), "1.2 kB");
        assert_eq!(bytes(2_400_000), "2.4 MB");
        assert_eq!(bytes(13_000_000), "13 MB");
        assert_eq!(bytes(3_100_000_000), "3.1 GB");
        assert_eq!(history(HistorySize { bytes: 2_400_000, samples: 18_240 }), "2.4 MB · 18,240 samples");
        assert_eq!(history(HistorySize { bytes: 0, samples: 1 }), "0 B · 1 sample");
    }
}
