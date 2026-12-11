//! Dictation, pure: talking to the agent instead of typing. A mic beside + (and its key) starts
//! a take; words land at the caret, settled ones in ink and the tail still being recognised in
//! faint italic; Stop or Enter keeps them and never sends; Esc throws the take away. A take
//! stops by itself after five minutes or thirty seconds of silence. Speech is turned into text
//! on this computer; the speech model is fetched once, after you agree.

use std::time::Duration;

/// The longest take.
pub const MAX_TAKE: Duration = Duration::from_secs(5 * 60);
/// Silence that ends a take.
pub const SILENCE: Duration = Duration::from_secs(30);
/// How many level dots the pill shows (the side chat's narrower box shows fewer).
pub const LEVEL_DOTS: usize = 18;
/// The side chat's pill.
pub const LEVEL_DOTS_NARROW: usize = 9;

/// The mic's tooltip.
pub const DICTATE: &str = "Dictate";
/// After the key in the tooltip.
pub const HOLD: &str = "· hold to talk";
/// The pill's button.
pub const STOP: &str = "Stop";
/// After Esc while listening.
pub const DISCARDS: &str = "discards";
/// The pill after Stop.
pub const FINISHING: &str = "Writing it down…";
/// A take that heard nothing.
pub const UNHEARD: &str = "Didn't hear anything. Nothing was added.";
/// The first-use card.
pub const OFFER_TITLE: &str = "Dictation runs on this computer";
/// Its buttons.
pub const OFFER_YES: &str = "Get it and start";
/// Declines for now.
pub const OFFER_NO: &str = "Not now";
/// The failure card's title.
pub const FAILED_TITLE: &str = "✗ Dictation stopped";
/// Starts again after a failure.
pub const TRY_AGAIN: &str = "Try again";

/// The first-use card's body for a model of `megabytes`.
pub fn offer_body(megabytes: u32) -> String {
    format!("Flashboard needs a speech model once ({megabytes} MB). Your voice never leaves this computer and isn't kept.")
}

/// The fetching pill's words.
pub fn fetching(got: u32, total: u32) -> String {
    format!("Getting the speech model · {got} of {total} MB")
}

/// Which computer the words are for, where it matters (the permission page).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum System {
    /// macOS.
    Mac,
    /// Windows.
    Windows,
    /// Linux and the others.
    Linux,
}

/// Why the mic can't be used right now: it is hatched, with the reason.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Blocked {
    /// The system hasn't allowed the app the microphone.
    NoPermission,
    /// No microphone is connected.
    NoMicrophone,
}

impl Blocked {
    /// The card's title, or the mic's reason.
    pub fn title(self) -> &'static str {
        match self {
            Self::NoPermission => "Flashboard can't use the microphone",
            Self::NoMicrophone => "No microphone found",
        }
    }

    /// Where to fix it, when the system has a page for it.
    pub fn fix(self, system: System) -> Option<String> {
        match (self, system) {
            (Self::NoPermission, System::Mac) => Some(String::from("Allow it in System Settings › Privacy & Security › Microphone, then try again.")),
            (Self::NoPermission, System::Windows) => Some(String::from("Allow it in Settings › Privacy & security › Microphone, then try again.")),
            (Self::NoPermission, System::Linux) => Some(String::from("Allow it in your desktop's privacy or sound settings, then try again.")),
            (Self::NoMicrophone, _) => None,
        }
    }
}

/// Whether dictation can start, as the speech port says.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Availability {
    /// This build has no speech engine: the mic isn't drawn.
    Off,
    /// Ready to listen.
    Ready,
    /// The speech model must be fetched first (megabytes).
    NeedsModel(u32),
    /// The mic can't be used right now.
    Blocked(Blocked),
}

/// What the speech engine says during a take.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Heard {
    /// How loud you are, 0 (quiet) to 100.
    Level(u8),
    /// The words so far: `settled` won't change, `tail` may.
    Words {
        /// Final.
        settled: String,
        /// Still being recognised.
        tail: String,
    },
    /// The take ended and every word settled.
    Done,
    /// The engine stopped; why, in words.
    Failed(String),
}

/// Where a take is.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Phase {
    /// Listening.
    Listening,
    /// Stopped: the last words are settling.
    Finishing,
}

/// One take: from the mic's press to its words landing in the box.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Take {
    /// Listening or finishing.
    pub phase: Phase,
    /// The loudness now, 0 to 100.
    pub level: u8,
    /// Final words.
    pub settled: String,
    /// Words still being recognised.
    pub tail: String,
    /// How long it has listened.
    pub elapsed: Duration,
    /// How long it has been quiet.
    pub quiet: Duration,
}

/// The loudness under which a moment counts as silence.
const QUIET_BELOW: u8 = 8;

impl Take {
    /// A take that has just started.
    pub fn new() -> Self {
        Self { phase: Phase::Listening, level: 0, settled: String::new(), tail: String::new(), elapsed: Duration::ZERO, quiet: Duration::ZERO }
    }

    /// Takes in what the engine heard. True when the take is over (done or failed).
    pub fn hear(&mut self, heard: Heard) -> bool {
        match heard {
            Heard::Level(level) => self.level = level.min(100),
            Heard::Words { settled, tail } => {
                self.settled = settled;
                self.tail = tail;
            }
            Heard::Done => {
                self.settled = joined(&self.settled, &self.tail);
                self.tail.clear();
                return true;
            }
            Heard::Failed(_) => return true,
        }
        false
    }

    /// `step` more time passed: true when the take should stop by itself.
    pub fn tick(&mut self, step: Duration) -> bool {
        self.elapsed = self.elapsed.saturating_add(step);
        if self.level < QUIET_BELOW {
            self.quiet = self.quiet.saturating_add(step);
        } else {
            self.quiet = Duration::ZERO;
        }
        self.phase == Phase::Listening && (self.elapsed >= MAX_TAKE || self.quiet >= SILENCE)
    }

    /// Stop was pressed: the last words settle.
    pub fn stop(&mut self) {
        self.phase = Phase::Finishing;
    }

    /// "0:07".
    pub fn timer(&self) -> String {
        let secs = self.elapsed.as_secs();
        format!("{}:{:02}", secs / 60, secs % 60)
    }

    /// How many of `dots` level dots are solid.
    pub fn dots(&self, dots: usize) -> usize {
        (usize::from(self.level) * dots).div_ceil(100).min(dots)
    }

    /// Everything heard, settled then tail.
    pub fn words(&self) -> String {
        joined(&self.settled, &self.tail)
    }
}

impl Default for Take {
    fn default() -> Self {
        Self::new()
    }
}

/// `a` and `b` with one space between, when both have words.
fn joined(a: &str, b: &str) -> String {
    match (a.trim().is_empty(), b.trim().is_empty()) {
        (true, _) => b.trim().to_owned(),
        (_, true) => a.trim().to_owned(),
        _ => format!("{} {}", a.trim(), b.trim()),
    }
}

/// `words` put into `draft` at byte `caret` (clamped to a char boundary), with a space on each
/// side where the neighbours are not already spaces: the new draft and the caret after the words.
pub fn insert(draft: &str, caret: usize, words: &str) -> (String, usize) {
    let words = words.trim();
    let mut at = caret.min(draft.len());
    while !draft.is_char_boundary(at) {
        at -= 1;
    }
    if words.is_empty() {
        return (draft.to_owned(), at);
    }
    let (before, after) = draft.split_at(at);
    let lead = if before.is_empty() || before.ends_with(char::is_whitespace) { "" } else { " " };
    let trail = if after.is_empty() || after.starts_with(char::is_whitespace) { "" } else { " " };
    let out = format!("{before}{lead}{words}{trail}{after}");
    let caret = before.len() + lead.len() + words.len();
    (out, caret)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn words_land_at_the_caret_with_spaces() {
        assert_eq!(insert("", 0, " hello "), ("hello".into(), 5));
        assert_eq!(insert("Fix the", 7, "tray menu"), ("Fix the tray menu".into(), 17));
        assert_eq!(insert("Fix menu", 4, "the tray"), ("Fix the tray menu".into(), 12));
        assert_eq!(insert("abc", 99, "d"), ("abc d".into(), 5));
        assert_eq!(insert("é", 1, "x"), ("x é".into(), 1), "a caret inside a char steps back");
        assert_eq!(insert("keep", 4, "  "), ("keep".into(), 4));
    }

    #[test]
    fn a_take_settles_its_tail_when_done() {
        let mut take = Take::new();
        assert!(!take.hear(Heard::Words { settled: "Now add".into(), tail: "the toggle".into() }));
        assert_eq!(take.words(), "Now add the toggle");
        take.stop();
        assert_eq!(take.phase, Phase::Finishing);
        assert!(take.hear(Heard::Done));
        assert_eq!((take.settled.as_str(), take.tail.as_str()), ("Now add the toggle", ""));
        assert!(Take::new().hear(Heard::Failed("model".into())));
    }

    #[test]
    fn a_take_stops_itself_after_silence_or_five_minutes() {
        let mut take = Take::new();
        take.hear(Heard::Level(60));
        assert!(!take.tick(Duration::from_secs(29)));
        take.hear(Heard::Level(2));
        assert!(!take.tick(Duration::from_secs(29)));
        assert!(take.tick(Duration::from_secs(1)), "30 s quiet");
        let mut long = Take::new();
        long.hear(Heard::Level(60));
        assert!(long.tick(MAX_TAKE));
        long.stop();
        assert!(!long.tick(Duration::from_secs(1)), "finishing never stops itself again");
    }

    #[test]
    fn the_timer_and_dots_read_the_take() {
        let mut take = Take::new();
        take.tick(Duration::from_secs(67));
        assert_eq!(take.timer(), "1:07");
        take.hear(Heard::Level(100));
        assert_eq!(take.dots(LEVEL_DOTS), LEVEL_DOTS);
        take.hear(Heard::Level(50));
        assert_eq!(take.dots(LEVEL_DOTS), 9);
        take.hear(Heard::Level(0));
        assert_eq!(take.dots(LEVEL_DOTS), 0);
    }

    #[test]
    fn a_blocked_mic_names_where_to_fix_it() {
        assert!(Blocked::NoPermission.fix(System::Mac).unwrap().contains("System Settings"));
        assert!(Blocked::NoPermission.fix(System::Windows).unwrap().starts_with("Allow it in Settings"));
        assert_eq!(Blocked::NoMicrophone.fix(System::Linux), None);
    }
}
