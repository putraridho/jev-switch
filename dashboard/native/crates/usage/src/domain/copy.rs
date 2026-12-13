//! Every sentence the Usage page says about a provider: failures, what to set up, stale
//! readings, and the quiet line under each meter. Tone: plain, specific, calm; sentence case;
//! the fact, then the next step. No error codes, no "Something went wrong". Numbers, times and
//! names come from `jev_usage_core::text`, the one formatter the tray shares.

use jev_usage_core::ipc::{CommandError, HourCycle, ProviderKey, Setup, StaleCause, Unavailable, UsageView};
use jev_usage_core::text::{self, LocalTime};
use jev_usage_core::time::{UnixMillis, UnixSeconds};

/// A sentence, and the command to copy when one helps.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Notice {
    /// What happened and what to do.
    pub text: String,
    /// A command or variable to copy.
    pub command: Option<&'static str>,
}

impl Notice {
    fn text(text: String) -> Self {
        Self { text, command: None }
    }

    fn with(text: String, command: Option<&'static str>) -> Self {
        Self { text, command }
    }
}

/// The provider's name ("Claude").
pub fn name(provider: ProviderKey) -> &'static str {
    text::provider_name(provider)
}

/// The login command, the same strings as `engine_bridge::login_command`.
pub fn login_command(provider: ProviderKey) -> Option<&'static str> {
    match provider {
        ProviderKey::Claude => Some("claude auth login"),
        ProviderKey::Codex => Some("codex login"),
        ProviderKey::Antigravity => Some("agy"),
        ProviderKey::Grok => Some("grok"),
        ProviderKey::DeepSeek => None,
    }
}

/// What to tell the user about a failure.
pub fn unavailable(reason: Unavailable, provider: ProviderKey) -> Notice {
    let name = name(provider);
    match reason {
        Unavailable::NotInstalled => Notice::text(format!("{name} isn't installed on this computer.")),
        // `agy` answers the same blank way when signed out and before any use.
        Unavailable::NotLoggedIn if provider == ProviderKey::Antigravity => {
            Notice::text("No Antigravity usage to show. Use agy once, and check you're signed in.".to_owned())
        }
        Unavailable::NotLoggedIn => Notice::with(format!("Not signed in to {name}."), login_command(provider)),
        Unavailable::Offline => Notice::text(format!("Can't reach {name}. Check your connection.")),
        Unavailable::Timeout => Notice::text(format!("{name} took too long to answer. It will try again.")),
        Unavailable::RateLimited => Notice::text(format!("{name} asked us to slow down. It will try again later.")),
        // DeepSeek has no login: the key to check is the variable it was read from.
        Unavailable::Unauthorized => Notice::with(
            format!("{name} didn't accept the saved credentials."),
            if provider == ProviderKey::DeepSeek { Some("DEEPSEEK_API_KEY") } else { login_command(provider) },
        ),
        Unavailable::ServerError => Notice::text(format!("{name} had a problem on its side. It will try again.")),
        Unavailable::Protocol => Notice::text(format!("{name} sent an answer this app doesn't understand.")),
        Unavailable::Io => Notice::text(format!("Couldn't read {name}'s data on this computer.")),
        Unavailable::Internal => Notice::text(format!("{name} could not be checked. It will try again.")),
    }
}

/// What the user has to do first.
pub fn setup(setup: Setup, provider: ProviderKey) -> Notice {
    let name = name(provider);
    match setup {
        Setup::UseGateway => Notice::with(
            format!("No {name} usage seen yet. Run jev-claude once and it appears here."),
            Some("jev-claude"),
        ),
        Setup::AddDeepSeekKey => Notice::with(format!("Add a {name} key to see your balance."), Some("DEEPSEEK_API_KEY")),
    }
}

/// Whether pressing Retry can help. After signing in or installing the CLI, Retry checks
/// again at once (the design's "State logged-out" and "State CLI-not-found"); refused
/// credentials need a new key or login first, so they offer only the command.
pub fn retryable(reason: Unavailable) -> bool {
    reason != Unavailable::Unauthorized
}

/// Whether the notice offers "Hide in Settings" ("State CLI-not-found", "State error"): the
/// provider is missing or failing on its side, so waiting will not fix it. Signing in has its
/// command, and a stale reading mends itself.
pub fn hideable(reason: Unavailable) -> bool {
    matches!(reason, Unavailable::NotInstalled | Unavailable::ServerError)
}

/// The two sentences of the quiet block for providers with no usage source.
pub const NO_SOURCE: [&str; 2] = ["No source Flashboard can read yet.", "Flashboard shows no number rather than a guess."];

/// How the page tells time: now, the user's zone and clock.
#[derive(Clone, Copy)]
pub struct Clock<'a> {
    /// Now.
    pub now: UnixMillis,
    /// The user's zone.
    pub local: &'a dyn LocalTime,
    /// 12- or 24-hour.
    pub hour: HourCycle,
}

impl Clock<'_> {
    /// How long ago `at` was ("2h 05m ago").
    pub fn age(&self, at: u64) -> String {
        text::age(UnixMillis(at), self.now, self.local, self.hour)
    }

    /// The wall-clock time of `at` ("2:14 PM").
    pub fn time_of_day(&self, at_ms: u64) -> String {
        text::time_of_day(UnixMillis(at_ms).seconds(), self.local, self.hour)
    }

    /// A moment in words: "today 14:00", "tomorrow 02:00", "Thu 02:00", "13 Dec 12:33".
    pub fn moment(&self, at_s: u64) -> String {
        text::reset_absolute(UnixSeconds(at_s), self.now.seconds(), self.local, self.hour)
    }
}

/// The one quiet line of a stale provider: when it was last seen, and why it is old.
pub fn stale_note(provider: ProviderKey, usage: &UsageView, clock: &Clock<'_>) -> Option<String> {
    let UsageView::Stale { reading, cause, .. } = usage else {
        return None;
    };
    let seen = clock.age(reading.observed_at);
    let name = name(provider);
    Some(match cause {
        StaleCause::Failing { .. } => format!("Can't reach {name} · last seen {seen}"),
        StaleCause::Quiet => format!("Last seen {seen} · updates when {name} is used"),
    })
}

/// A countdown or time never splits across lines ("3d 6h", "9:00 AM").
fn keep(text: &str) -> String {
    text.replace(' ', "\u{a0}")
}

/// The quiet line under a window meter, at both widths.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Caption {
    /// Medium and up: "Reset today 12:23 PM · waiting for your next request".
    pub wide: String,
    /// A compact card leaves "today" out of an ended window's reset: "Reset 12:23 PM · …".
    pub compact: String,
}

impl Caption {
    /// A line that reads the same at every width.
    pub fn same_at_every_width(text: String) -> Self {
        Self { compact: text.clone(), wide: text }
    }
}

/// The quiet line under a window meter: when it resets, or that it is past the warn mark.
pub fn caption(resets_at: Option<u64>, elapsed: bool, raised: bool, warn_at: u8, clock: &Clock<'_>) -> Caption {
    let Some(resets_at) = resets_at else {
        return Caption::same_at_every_width("Reset time unknown".to_owned());
    };
    // The time itself never splits ("9:00 AM"); "Mon 9:00 AM" may break before it.
    let at = clock.moment(resets_at).replace(" AM", "\u{a0}AM").replace(" PM", "\u{a0}PM");
    let time = at.strip_prefix("today ").unwrap_or(&at);
    let left = text::countdown(UnixSeconds(resets_at), clock.now.seconds());
    match left {
        Some(left) if !elapsed && raised => Caption::same_at_every_width(format!("Past the {warn_at}% mark. Resets in {}", keep(&left))),
        // The countdown already says it is today: "Resets in 2h 14m · 4:30 PM".
        Some(left) if !elapsed => Caption::same_at_every_width(format!("Resets in {} · {time}", keep(&left))),
        _ => Caption {
            wide: format!("Reset {at} · waiting for your next request"),
            compact: format!("Reset {time} · waiting for your next request"),
        },
    }
}

/// The meter's detail card: what the dot grid cannot say, one line each.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Detail {
    /// "84.0%": the share used to a tenth.
    pub used: String,
    /// When the window resets: "Today, 4:30 PM", "Mon 1 Dec, 10:00 AM".
    pub reset: String,
    /// "OK", "Near limit" or "Critical".
    pub status: &'static str,
    /// When the reading was taken: "2:20 PM".
    pub seen_at: String,
}

pub(crate) const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// The exact reset in the detail card: "Today, 4:30 PM", or the weekday and date for any
/// other day ("Mon 1 Dec, 10:00 AM").
pub fn exact_reset(at_s: u64, clock: &Clock<'_>) -> String {
    let (target, today) = (clock.local.local(UnixSeconds(at_s)), clock.local.local(clock.now.seconds()));
    let time = text::time_of_day(UnixSeconds(at_s), clock.local, clock.hour);
    if (target.year, target.month, target.day) == (today.year, today.month, today.day) {
        return format!("Today, {time}");
    }
    let weekday = WEEKDAYS.get(usize::from(target.weekday)).copied().unwrap_or_default();
    let month = MONTHS.get(usize::from(target.month).saturating_sub(1)).copied().unwrap_or_default();
    format!("{weekday} {} {month}, {time}", target.day)
}

/// The share used to a tenth, cut as the service cuts: 8400 basis points is "84.0%".
pub fn used_tenths(used_bp: u16) -> String {
    let tenths = used_bp / 10;
    format!("{}.{}%", tenths / 10, tenths % 10)
}

/// A reading older than this is old: the header says "Last good read", a balance says when.
const OLD_AFTER_S: u64 = 300;

/// How long ago `at_ms` was in the header's words ("40 s ago", "14 min ago", "2 h ago",
/// "2 days ago"), and whether that is old.
pub fn ago(at_ms: u64, clock: &Clock<'_>) -> (String, bool) {
    let seconds = clock.now.0.saturating_sub(at_ms) / 1000;
    let amount = match seconds {
        0..=59 => format!("{seconds}\u{2009}s"),
        60..=3599 => format!("{} min", seconds / 60),
        3600..=86_399 => format!("{} h", seconds / 3600),
        86_400..=172_799 => "1 day".to_owned(),
        _ => format!("{} days", seconds / 86_400),
    };
    (format!("{amount} ago"), seconds > OLD_AFTER_S)
}

/// The header's freshness: "Updated 40 s ago", "Updated 1 min ago", "Updated 2 h ago", and
/// whether it is old enough (past five minutes) to say "Last good read" instead.
pub fn freshness(at_ms: u64, clock: &Clock<'_>) -> (String, bool) {
    match ago(at_ms, clock) {
        (_, true) => (format!("Last good read {}", clock.age(at_ms)), true),
        (amount, false) => (format!("Updated {amount}"), false),
    }
}

/// The line under a balance: whether it can be spent, and when it was read once that is old
/// ("Available · checked 14 min ago").
pub fn balance_caption(usable: bool, observed_at: u64, clock: &Clock<'_>) -> String {
    let state = if usable { "Available" } else { "Not usable" };
    match ago(observed_at, clock) {
        (amount, true) => format!("{state} · checked {amount}"),
        (_, false) => state.to_owned(),
    }
}

/// Where the history's numbers come from, under the chart.
pub fn source_line(provider: ProviderKey) -> &'static str {
    match provider {
        ProviderKey::Claude => "Source: gateway log (updates when you use jev-claude)",
        ProviderKey::Codex => "Source: the Codex app-server (asked every few minutes)",
        ProviderKey::DeepSeek => "Source: DeepSeek balance (asked every few minutes)",
        ProviderKey::Antigravity => "Source: agy /usage (asked every 15 minutes)",
        ProviderKey::Grok => "Source: none yet",
    }
}

/// The words of a failed history load: the heading, why (the readings beside it stay live,
/// the controls keep their values), and the line "Copy details" puts on the clipboard.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HistoryFailure {
    /// "History isn't available right now."
    pub title: &'static str,
    /// The explanation.
    pub body: String,
    /// For a bug report.
    pub details: String,
}

/// What was asked when the history failed.
#[derive(Clone, Copy, Debug)]
pub struct HistoryAsk<'a> {
    /// The provider.
    pub provider: ProviderKey,
    /// "5-hour".
    pub meter: &'a str,
    /// "Day".
    pub range: &'a str,
}

/// The failure's words; `where_` says where the live readings are ("on the left", "above").
pub fn history_failure(error: CommandError, where_: &str, ask: HistoryAsk<'_>) -> HistoryFailure {
    let (cause, code) = match error {
        CommandError::Io => ("Flashboard couldn't read its history file", "io"),
        CommandError::StoreUnavailable => ("The history store isn't open", "store_unavailable"),
        CommandError::Busy => ("The history store is busy", "busy"),
        CommandError::NotEnabled => ("History is switched off", "not_enabled"),
        CommandError::InvalidArgument => ("Flashboard asked for a range it can't draw", "invalid_argument"),
        CommandError::Internal => ("Flashboard couldn't load the history", "internal"),
    };
    HistoryFailure {
        title: "History isn't available right now.",
        body: format!(
            "The readings {where_} are current. {cause}, so there is nothing to draw. Range and meter keep your choice."
        ),
        details: format!("History for {} {}, {}: {code}", name(ask.provider), ask.meter, ask.range),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) use crate::infrastructure::fixture::{Jakarta, NOW_MS};

    pub(crate) fn clock() -> Clock<'static> {
        Clock { now: UnixMillis(NOW_MS), local: &Jakarta, hour: HourCycle::H12 }
    }

    #[test]
    fn captions_say_when_the_window_resets() {
        let c = clock();
        let in_2h14m = NOW_MS / 1000 + 2 * 3600 + 14 * 60;
        assert_eq!(caption(Some(in_2h14m), false, false, 80, &c).wide, "Resets in 2h\u{a0}14m · 4:30\u{a0}PM");
        let in_3d6h = NOW_MS / 1000 + 3 * 86_400 + 6 * 3600;
        assert_eq!(caption(Some(in_3d6h), false, true, 80, &c).compact, "Past the 80% mark. Resets in 3d\u{a0}6h");
        assert_eq!(caption(None, false, false, 80, &c).wide, "Reset time unknown");
        let earlier = NOW_MS / 1000 - 600;
        let ended = caption(Some(earlier), true, false, 80, &c);
        assert_eq!(ended.wide, "Reset today 2:06\u{a0}PM · waiting for your next request");
        assert_eq!(ended.compact, "Reset 2:06\u{a0}PM · waiting for your next request");
        // Another day keeps its day at every width.
        let yesterday = caption(Some(NOW_MS / 1000 - 86_400), true, false, 80, &c);
        assert_eq!(yesterday.wide, yesterday.compact);
    }

    #[test]
    fn the_detail_card_says_the_exact_reset_and_the_share_to_a_tenth() {
        let c = clock();
        let at = |s: u64| NOW_MS / 1000 + s;
        assert_eq!(exact_reset(at(2 * 3600 + 14 * 60), &c), "Today, 4:30 PM");
        assert_eq!(exact_reset(at(4 * 86_400 + 2 * 3600), &c), "Fri 18 Dec, 4:16 PM");
        assert_eq!(used_tenths(8400), "84.0%");
        assert_eq!(used_tenths(6249), "62.4%");
        assert_eq!(used_tenths(10_000), "100.0%");
    }

    #[test]
    fn notices_name_the_fix() {
        assert_eq!(
            unavailable(Unavailable::NotLoggedIn, ProviderKey::Codex),
            Notice { text: "Not signed in to Codex.".to_owned(), command: Some("codex login") }
        );
        assert_eq!(unavailable(Unavailable::Unauthorized, ProviderKey::DeepSeek).command, Some("DEEPSEEK_API_KEY"));
        assert!(retryable(Unavailable::NotLoggedIn));
        assert!(retryable(Unavailable::NotInstalled));
        assert!(!retryable(Unavailable::Unauthorized));
        assert!(hideable(Unavailable::NotInstalled) && hideable(Unavailable::ServerError));
        assert!(!hideable(Unavailable::NotLoggedIn) && !hideable(Unavailable::Offline));
        assert!(retryable(Unavailable::Offline));
    }

    #[test]
    fn a_failed_history_says_the_readings_still_hold() {
        let ask = HistoryAsk { provider: ProviderKey::Claude, meter: "5-hour", range: "Day" };
        let words = history_failure(CommandError::Io, "on the left", ask);
        assert_eq!(
            words.body,
            "The readings on the left are current. Flashboard couldn't read its history file, so there is nothing to draw. Range and meter keep your choice."
        );
        assert_eq!(words.details, "History for Claude 5-hour, Day: io");
    }

    #[test]
    fn freshness_turns_into_last_good_read_after_five_minutes() {
        let c = clock();
        assert_eq!(freshness(NOW_MS - 60_000, &c), ("Updated 1 min ago".to_owned(), false));
        assert!(freshness(NOW_MS - 3 * 3600 * 1000, &c).1);
    }

    #[test]
    fn an_old_balance_says_when_it_was_checked() {
        let c = clock();
        assert_eq!(balance_caption(true, NOW_MS - 60_000, &c), "Available");
        assert_eq!(balance_caption(true, NOW_MS - 14 * 60_000, &c), "Available · checked 14 min ago");
        assert_eq!(balance_caption(false, NOW_MS - 60_000, &c), "Not usable");
    }
}
