//! The context meter and the context card, pure: how much of the model's window the session
//! holds, what the meter's ten dots and share say, who can still take the next turn, and what
//! compacting would do. Numbers come from the last turn's reported size and the model's
//! window (through the `ContextUse` port); nothing here guesses either: a size the provider
//! did not report is "?", and it never compacts by itself.

use super::transcript::Text;

/// From this share of the window the meter turns ink and offers Compact.
pub const SOON_AT: u8 = 70;
/// From this share the meter is alert, and Auto compacts at the next turn when it is on.
pub const FULL_AT: u8 = 90;
/// The dots in the meter, one per tenth of the window.
pub const DOTS: usize = 10;

/// "Compact" on the meter, the card's button and the slash command.
pub const COMPACT: &str = "Compact";
/// What the meter says while the read-only call runs.
pub const COMPACTING: &str = "Compacting…";
/// What the meter says when the provider reported no trustworthy size.
pub const UNKNOWN: &str = "?";
/// The card's field for what to keep.
pub const KEEP_PLACEHOLDER: &str = "What to keep (optional), e.g. the Theme work";
/// The card's auto-compact switch.
pub const AUTO_LABEL: &str = "Compact by itself at 90%";
/// What the switch measures against.
pub const AUTO_DETAIL: &str = "of the smallest window Auto may use";
/// The card's heading for who can take the next turn.
pub const FITS_HEADING: &str = "Who can take the next turn";
/// Auto is choosing the model.
pub const FITS_AUTO: &str = "AUTO";
/// The card's title.
pub const CARD_TITLE: &str = "Context";

/// The session's size as the last turn reported it, against a window.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Reading {
    /// Tokens the last request held; `None` when the provider did not report them.
    pub used: Option<u64>,
    /// The window of the model the next turn would use; `None` when it is not known.
    pub window: Option<u64>,
}

/// Where a reading puts the meter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Level {
    /// Under 70%: muted, nothing to do.
    Calm,
    /// 70 to 89%: ink, with Compact.
    Soon,
    /// 90% and over: alert, with Compact.
    Full,
    /// The size or the window is not known: hollow dots and "?".
    Unknown,
}

impl Reading {
    /// The share of the window held, rounded, at most 100; `None` when either number is
    /// missing or the window is empty.
    pub fn percent(&self) -> Option<u8> {
        let (used, window) = (self.used?, self.window.filter(|w| *w > 0)?);
        Some(((used as f64 * 100.0 / window as f64).round().min(100.0)) as u8)
    }

    /// Which of the meter's four states it is in.
    pub fn level(&self) -> Level {
        match self.percent() {
            None => Level::Unknown,
            Some(p) if p >= FULL_AT => Level::Full,
            Some(p) if p >= SOON_AT => Level::Soon,
            Some(_) => Level::Calm,
        }
    }
}

/// The meter as it is drawn.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Meter {
    /// Its state.
    pub level: Level,
    /// The dots filled, of [`DOTS`].
    pub dots: usize,
    /// The words beside the dots: "30%", "?", "Compacting…".
    pub label: Text,
    /// Whether "Compact" shows as a link (not while it compacts).
    pub offers_compact: bool,
    /// A compacting call is running.
    pub compacting: bool,
}

impl Meter {
    /// The meter for `reading`, while a compacting call runs or not.
    pub fn of(reading: Reading, compacting: bool) -> Self {
        let level = reading.level();
        let percent = reading.percent();
        let dots = percent.map_or(0, |p| ((f32::from(p) / 10.0).round() as usize).min(DOTS));
        let label: Text = if compacting {
            COMPACTING.into()
        } else {
            match percent {
                Some(p) => format!("{p}%").into(),
                None => UNKNOWN.into(),
            }
        };
        Self { level, dots, label, offers_compact: !compacting && matches!(level, Level::Soon | Level::Full), compacting }
    }

    /// The accessible name: "Context 30% full", "Context size not reported".
    pub fn name(&self) -> String {
        match (self.compacting, self.level) {
            (true, _) => "Context, compacting".to_owned(),
            (false, Level::Unknown) => "Context size not reported".to_owned(),
            (false, _) => format!("Context {} full", self.label),
        }
    }
}

/// A token count as the design writes it: "412", "0.4k", "1.6k", "14k", "296k", "1M", "1.2M".
pub fn tokens(n: u64) -> String {
    let trim = |s: String| s.strip_suffix(".0").map_or(s.clone(), str::to_owned);
    match n {
        0 => "0".to_owned(),
        1..=9_999 => format!("{}k", trim(format!("{:.1}", n as f64 / 1_000.0))),
        10_000..=999_499 => format!("{}k", (n as f64 / 1_000.0).round() as u64),
        _ => format!("{}M", trim(format!("{:.1}", n as f64 / 1_000_000.0))),
    }
}

/// One model the card says can or cannot take the next turn.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Fit {
    /// "Claude".
    pub provider: Text,
    /// "Sonnet 5.5 · 1M".
    pub model: Text,
    /// What the session would be of this model's window, in percent, when it fits.
    pub percent: Option<u8>,
    /// A note beside a fitting model ("last turn").
    pub note: Text,
    /// What it would need with the answer, when the session no longer fits ("320k").
    pub needs: Option<u64>,
}

impl Fit {
    /// The model takes the next turn.
    pub fn fits(&self) -> bool {
        self.needs.is_none()
    }

    /// The hatched row's reason: "needs 320k with the answer".
    pub fn reason(&self) -> Option<String> {
        self.needs.map(|n| format!("needs {} with the answer", tokens(n)))
    }
}

/// What the cache on the answering provider saves, while it is warm.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WarmCache {
    /// Minutes left until it goes cold.
    pub minutes: u32,
    /// What the next turn counts as while it is warm.
    pub counts_as: u64,
}

/// A stretch of a sentence, plain or bold.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Span {
    /// The words.
    pub text: String,
    /// Bold.
    pub bold: bool,
}

fn plain(text: impl Into<String>) -> Span {
    Span { text: text.into(), bold: false }
}

fn bold(text: impl Into<String>) -> Span {
    Span { text: text.into(), bold: true }
}

/// Everything the card says.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Card {
    /// Who measured: "Claude Sonnet 5.5".
    pub model: Text,
    /// The provider's name ("Claude"), for the cost line.
    pub provider: Text,
    /// The reading.
    pub reading: Reading,
    /// What the tokens are made of, largest first ("Conversation, 18 turns", 231k).
    pub parts: Vec<(Text, u64)>,
    /// Who can take the next turn.
    pub fits: Vec<Fit>,
    /// The warm cache, when the provider has one.
    pub cache: Option<WarmCache>,
    /// What the session would be after compacting, when it can be told.
    pub after: Option<u64>,
    /// What the compacting call costs ("about +1% of 5-hour").
    pub cost: Option<Text>,
    /// Whether it compacts by itself at 90%; `None` when this session cannot.
    pub auto: Option<bool>,
}

impl Card {
    /// The big number: "296k", or "?" when it was not reported.
    pub fn headline(&self) -> String {
        self.reading.used.map_or_else(|| UNKNOWN.to_owned(), tokens)
    }

    /// The line beside it: "of 1M · 30%", "window not reported".
    pub fn of_line(&self) -> String {
        match (self.reading.window, self.reading.percent()) {
            (Some(window), Some(p)) => format!("of {} · {p}%", tokens(window)),
            (Some(window), None) => format!("of {}", tokens(window)),
            (None, _) => "the provider did not report the window".to_owned(),
        }
    }

    /// The line at the top right: "measured on the last turn · Claude Sonnet 5.5".
    pub fn measured(&self) -> String {
        format!("measured on the last turn · {}", self.model)
    }

    /// The twenty-dot bar's filled dots.
    pub fn bar(&self, of: usize) -> usize {
        self.reading.percent().map_or(0, |p| (usize::from(p) * of / 100).max(usize::from(p > 0)))
    }

    /// What each turn reads now, and what the warm cache saves.
    pub fn reads(&self) -> Option<Vec<Span>> {
        let used = self.reading.used?;
        let mut spans = vec![plain("Each turn now reads "), bold(tokens(used)), plain(".")];
        match self.cache {
            Some(cache) => {
                let minutes = if cache.minutes == 1 { "1 more minute".to_owned() } else { format!("{} more minutes", cache.minutes) };
                spans.push(plain(format!(" The cache on {} is warm for about {minutes}, so the next turn counts as about ", self.provider)));
                spans.push(bold(tokens(cache.counts_as)));
                spans.push(plain(". Compacting starts a cold cache."));
            }
            None => spans.push(plain(" Compacting starts a cold cache.")),
        }
        Some(spans)
    }

    /// The button: "Compact to about 22k", or just "Compact" when the size after is not known.
    pub fn compact_label(&self) -> String {
        match self.after {
            Some(after) => format!("{COMPACT} to about {}", tokens(after)),
            None => COMPACT.to_owned(),
        }
    }

    /// The line beside the button: "One read-only call on Claude, about +1% of 5-hour".
    pub fn cost_line(&self) -> String {
        match &self.cost {
            Some(cost) => format!("One read-only call on {}, {cost}", self.provider),
            None => format!("One read-only call on {}", self.provider),
        }
    }
}

/// The meter when the window is smaller than the session ("Pinned to a small window"): what it
/// would say beside the meter and below it.
pub fn near_line(used: u64, window: u64, model: &str) -> String {
    format!("{} of {} · {model}", tokens(used), tokens(window))
}

/// What the compact failed line says ("Couldn't compact: Claude returned no summary. Nothing
/// changed.").
pub fn failure(why: &str) -> String {
    format!("Couldn't compact: {why}. Nothing changed.")
}

/// A finished compacting, for the divider in the transcript.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Compacted {
    /// The turns folded into the summary.
    pub turns: u32,
    /// The size before.
    pub before: u64,
    /// The size after.
    pub after: u64,
    /// When, as the clock shows it ("3:11 PM").
    pub at: Text,
}

impl Compacted {
    /// "Compacted 18 turns · 296k → 22k · 3:11 PM".
    pub fn line(&self) -> String {
        let turns = if self.turns == 1 { "1 turn".to_owned() } else { format!("{} turns", self.turns) };
        format!("Compacted {turns} · {} → {} · {}", tokens(self.before), tokens(self.after), self.at)
    }
}

/// Why compacting did not happen; nothing changed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CompactError {
    /// The provider answered with no summary ("Claude returned no summary").
    NoSummary(Text),
    /// This session cannot compact (a provider or adapter without a way to).
    Unavailable,
    /// A turn is running: it compacts when the turn ends.
    Busy,
}

impl CompactError {
    /// The words for the failed line.
    pub fn words(&self) -> String {
        match self {
            Self::NoSummary(who) => failure(&format!("{who} returned no summary")),
            Self::Unavailable => failure("this session has no way to compact"),
            Self::Busy => failure("a turn is running"),
        }
    }
}

/// Whether Auto compacts before the next turn: the switch is on and the session holds at least
/// [`FULL_AT`] of the smallest window Auto may use. A size not reported never does.
pub fn auto_compacts(on: bool, used: Option<u64>, smallest_window: Option<u64>) -> bool {
    match (on, used, smallest_window) {
        (true, Some(used), Some(window)) if window > 0 => u128::from(used) * 100 >= u128::from(window) * u128::from(FULL_AT),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(percent: u64) -> Reading {
        Reading { used: Some(percent * 10_000), window: Some(1_000_000) }
    }

    #[test]
    fn the_meter_is_muted_under_70_ink_from_70_alert_from_90_and_hollow_when_not_reported() {
        assert_eq!(at(30).level(), Level::Calm);
        assert_eq!(at(69).level(), Level::Calm);
        assert_eq!(at(70).level(), Level::Soon);
        assert_eq!(at(89).level(), Level::Soon);
        assert_eq!(at(90).level(), Level::Full);
        assert_eq!(Reading { used: None, window: Some(1) }.level(), Level::Unknown);
        assert_eq!(Reading { used: Some(1), window: None }.level(), Level::Unknown);
        assert_eq!(Reading { used: Some(1), window: Some(0) }.level(), Level::Unknown);
    }

    #[test]
    fn dots_follow_tenths_and_compact_shows_from_70() {
        let m = Meter::of(at(30), false);
        assert_eq!((m.dots, &*m.label, m.offers_compact), (3, "30%", false));
        let m = Meter::of(at(78), false);
        assert_eq!((m.dots, &*m.label, m.offers_compact), (8, "78%", true));
        let m = Meter::of(at(92), false);
        assert_eq!((m.dots, m.level), (9, Level::Full));
        assert_eq!(Meter::of(at(2), false).dots, 0);
        let unknown = Meter::of(Reading::default(), false);
        assert_eq!((unknown.dots, &*unknown.label, unknown.offers_compact), (0, "?", false));
        let busy = Meter::of(at(78), true);
        assert_eq!((&*busy.label, busy.offers_compact, busy.dots), ("Compacting…", false, 8));
        assert_eq!(Meter::of(Reading { used: Some(5), window: Some(1) }, false).dots, 10);
    }

    #[test]
    fn tokens_are_written_as_the_design_writes_them() {
        assert_eq!(tokens(0), "0");
        assert_eq!(tokens(400), "0.4k");
        assert_eq!(tokens(1_600), "1.6k");
        assert_eq!(tokens(2_000), "2k");
        assert_eq!(tokens(14_000), "14k");
        assert_eq!(tokens(296_000), "296k");
        assert_eq!(tokens(412_000), "412k");
        assert_eq!(tokens(1_000_000), "1M");
        assert_eq!(tokens(1_300_000), "1.3M");
    }

    fn card() -> Card {
        Card {
            model: "Claude Sonnet 5.5".into(),
            provider: "Claude".into(),
            reading: Reading { used: Some(296_000), window: Some(1_000_000) },
            parts: vec![],
            fits: vec![],
            cache: Some(WarmCache { minutes: 3, counts_as: 34_000 }),
            after: Some(22_000),
            cost: Some("about +1% of 5-hour".into()),
            auto: Some(true),
        }
    }

    #[test]
    fn the_card_words_the_numbers() {
        let card = card();
        assert_eq!(card.headline(), "296k");
        assert_eq!(card.of_line(), "of 1M · 30%");
        assert_eq!(card.measured(), "measured on the last turn · Claude Sonnet 5.5");
        assert_eq!(card.compact_label(), "Compact to about 22k");
        assert_eq!(card.cost_line(), "One read-only call on Claude, about +1% of 5-hour");
        assert_eq!(card.bar(20), 6);
        let reads: String = card.reads().unwrap_or_default().iter().map(|s| s.text.as_str()).collect();
        assert_eq!(reads, "Each turn now reads 296k. The cache on Claude is warm for about 3 more minutes, so the next turn counts as about 34k. Compacting starts a cold cache.");
    }

    #[test]
    fn a_card_without_a_window_or_a_size_says_so_and_never_invents_one() {
        let card = Card { reading: Reading { used: Some(10_000), window: None }, after: None, cache: None, ..card() };
        assert_eq!(card.of_line(), "the provider did not report the window");
        assert_eq!(card.compact_label(), "Compact");
        assert_eq!(card.bar(20), 0);
        let none = Card { reading: Reading::default(), ..card };
        assert_eq!(none.headline(), "?");
        assert!(none.reads().is_none());
    }

    #[test]
    fn a_fit_that_no_longer_fits_says_what_it_needs() {
        let fit = Fit { provider: "Codex".into(), model: "gpt-6.2-astra · 272k".into(), percent: None, note: "".into(), needs: Some(320_000) };
        assert!(!fit.fits());
        assert_eq!(fit.reason().as_deref(), Some("needs 320k with the answer"));
    }

    #[test]
    fn the_divider_and_the_failure_line_read_as_the_design() {
        let done = Compacted { turns: 18, before: 296_000, after: 22_000, at: "3:11 PM".into() };
        assert_eq!(done.line(), "Compacted 18 turns · 296k → 22k · 3:11 PM");
        assert_eq!(CompactError::NoSummary("Claude".into()).words(), "Couldn't compact: Claude returned no summary. Nothing changed.");
        assert_eq!(near_line(251_000, 272_000, "gpt-6.2-astra"), "251k of 272k · gpt-6.2-astra");
    }

    #[test]
    fn auto_compacts_only_when_on_reported_and_at_90() {
        assert!(auto_compacts(true, Some(900_000), Some(1_000_000)));
        assert!(!auto_compacts(true, Some(899_000), Some(1_000_000)));
        assert!(!auto_compacts(false, Some(990_000), Some(1_000_000)));
        assert!(!auto_compacts(true, None, Some(1_000_000)));
        assert!(!auto_compacts(true, Some(990_000), None));
    }
}
