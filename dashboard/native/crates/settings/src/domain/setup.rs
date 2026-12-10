//! The provider setup sheet (Provider setup · v1): the steps a provider that isn't set up
//! goes through (install the CLI, sign in or add a key, ready), where it stands, and every
//! sentence the sheet says. Pure: the sheet moves on when the usage service reports the
//! provider's new standing, never by guessing.
//!
//! Flashboard runs nothing and keeps no secret here: the commands the user runs are shown for
//! copying, and a key goes in the env file the usage service already reads.

use flashboard_usage::domain::copy;
use jev_usage_core::ipc::{MeterView, ProviderKey, ReadingView, Setup, StaleCause, Unavailable, UsageView};
use jev_usage_core::quantity::Percent;
use jev_usage_core::text;

/// Where keys live; the usage service and jev-code read them from there.
pub const ENV_FILE: &str = "~/.jev-router.env";

/// What a provider is missing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Need {
    /// Its CLI isn't on the PATH.
    Install,
    /// Its CLI is signed out (or its sign-in was refused).
    SignIn,
    /// It takes a key and has none.
    Key,
    /// Its key was refused.
    KeyRefused,
}

impl Need {
    /// The one action that fixes it, as the row's link says it ("Install").
    pub fn fix(self) -> &'static str {
        match self {
            Self::Install => "Install",
            Self::SignIn => "Sign in",
            Self::Key => "Add key",
            Self::KeyRefused => "Replace key",
        }
    }

    /// The step that deals with it.
    pub fn step(self) -> Step {
        match self {
            Self::Install => Step::Install,
            Self::SignIn => Step::SignIn,
            Self::Key | Self::KeyRefused => Step::Key,
        }
    }
}

/// Where a provider stands, as far as setup goes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Standing {
    /// Missing something the sheet can fix.
    Needs(Need),
    /// Set up: it answered.
    Ready,
    /// Not known yet, or failing for a reason setup can't fix (offline, a server error).
    Unknown,
}

/// Where `provider` stands, from the usage service's view of it.
pub fn standing(provider: ProviderKey, usage: &UsageView) -> Standing {
    match usage {
        UsageView::Known { .. } | UsageView::Stale { cause: StaleCause::Quiet, .. } => Standing::Ready,
        UsageView::Unavailable { reason: Unavailable::NotInstalled } => Standing::Needs(Need::Install),
        UsageView::Unavailable { reason: Unavailable::NotLoggedIn } => Standing::Needs(Need::SignIn),
        UsageView::Unavailable { reason: Unavailable::Unauthorized } | UsageView::Stale { cause: StaleCause::Failing { reason: Unavailable::Unauthorized }, .. } => {
            Standing::Needs(if key_only(provider) { Need::KeyRefused } else { Need::SignIn })
        }
        UsageView::NotConfigured { setup: Setup::AddDeepSeekKey } => Standing::Needs(Need::Key),
        _ => Standing::Unknown,
    }
}

/// Whether `provider` has no CLI to install or sign in to, only a key (DeepSeek's balance).
pub fn key_only(provider: ProviderKey) -> bool {
    provider == ProviderKey::DeepSeek
}

/// A step of the sheet.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Step {
    /// Install the CLI.
    Install,
    /// Sign in with the provider's own login.
    SignIn,
    /// Add an API key.
    Key,
    /// Confirm it works.
    Ready,
}

impl Step {
    /// Its name on the strip of steps ("Sign in").
    pub fn name(self) -> &'static str {
        match self {
            Self::Install => "Install",
            Self::SignIn => "Sign in",
            Self::Key => "API key",
            Self::Ready => "Ready",
        }
    }
}

/// The steps a CLI provider goes through, shown as the strip.
const CLI_STEPS: [Step; 3] = [Step::Install, Step::SignIn, Step::Ready];

/// What the step is waiting on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Phase {
    /// For the user to run the command (or add the key).
    Waiting,
    /// For the usage service to look again.
    Checking,
    /// It looked again and nothing changed.
    Still,
    /// The provider refused the key.
    Refused,
}

/// How a step shows on the strip.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mark {
    /// Behind: a full dot, muted words.
    Done,
    /// The step open: a full dot, ink words, semibold.
    Current,
    /// Ahead: a ring, faint words.
    Ahead,
}

/// A button the sheet offers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    /// Ask the usage service to look at the provider again.
    CheckAgain,
    /// Close without finishing.
    Cancel,
    /// Close, finished.
    Done,
    /// Open the provider's page on Usage.
    ShowOnUsage,
}

/// The setup sheet for one provider: the step open and what it waits on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Sheet {
    /// Which provider.
    pub provider: ProviderKey,
    /// The step open.
    pub step: Step,
    /// What it waits on.
    pub phase: Phase,
}

impl Sheet {
    /// The sheet for `provider`, open at the step that's missing (steps already done are
    /// skipped: a signed-out provider starts at Sign in).
    pub fn open(provider: ProviderKey, standing: Standing) -> Self {
        let step = match standing {
            Standing::Needs(need) => need.step(),
            Standing::Ready => Step::Ready,
            Standing::Unknown if key_only(provider) => Step::Key,
            Standing::Unknown => Step::Install,
        };
        let phase = if standing == Standing::Needs(Need::KeyRefused) { Phase::Refused } else { Phase::Waiting };
        Self { provider, step, phase }
    }

    /// The user asked to look again.
    #[must_use]
    pub fn check(self) -> Self {
        if self.step == Step::Ready {
            return self;
        }
        Self { phase: Phase::Checking, ..self }
    }

    /// The usage service reported `standing`: the sheet moves to the step that's missing now
    /// (forward or back), or says that nothing changed when it was checking.
    #[must_use]
    pub fn observe(self, standing: Standing) -> Self {
        let checking = self.phase == Phase::Checking;
        match standing {
            Standing::Ready => Self { step: Step::Ready, phase: Phase::Waiting, ..self },
            Standing::Needs(need) if need.step() != self.step => Self::open(self.provider, standing),
            Standing::Needs(Need::KeyRefused) => Self { phase: Phase::Refused, ..self },
            Standing::Needs(_) if checking => Self { phase: Phase::Still, ..self },
            Standing::Needs(_) | Standing::Unknown => self,
        }
    }

    /// A check has had its time: what `standing` says, and "nothing changed" if it says
    /// nothing new.
    #[must_use]
    pub fn settle(self, standing: Standing) -> Self {
        let next = self.observe(standing);
        if next.phase == Phase::Checking {
            Self { phase: Phase::Still, ..next }
        } else {
            next
        }
    }

    /// The strip of steps; empty for a key-only provider, which has one step before Ready.
    pub fn steps(&self) -> &'static [Step] {
        if key_only(self.provider) {
            &[]
        } else {
            &CLI_STEPS
        }
    }

    /// How `step` shows on the strip.
    pub fn mark(&self, step: Step) -> Mark {
        match step.cmp(&self.step) {
            std::cmp::Ordering::Less => Mark::Done,
            std::cmp::Ordering::Equal => Mark::Current,
            std::cmp::Ordering::Greater => Mark::Ahead,
        }
    }

    /// The two buttons, left to right, each with whether it is the filled (primary) one.
    pub fn actions(&self) -> [(Action, bool); 2] {
        match self.step {
            Step::Install | Step::Key => [(Action::CheckAgain, true), (Action::Cancel, false)],
            Step::SignIn => [(Action::CheckAgain, false), (Action::Cancel, false)],
            Step::Ready => [(Action::ShowOnUsage, true), (Action::Done, false)],
        }
    }

    /// The small uppercase line at the top ("Set up Codex").
    pub fn kicker(&self) -> String {
        format!("Set up {}", copy::name(self.provider))
    }

    /// The serif title ("Install Codex").
    pub fn title(&self) -> String {
        let name = copy::name(self.provider);
        match self.step {
            Step::Install => format!("Install {name}"),
            Step::SignIn => format!("Sign in to {name}"),
            Step::Key => format!("Add your {name} key"),
            Step::Ready => format!("{name} is ready"),
        }
    }

    /// What to do, under the title; `plan` is the plan the provider reports once ready.
    pub fn body(&self, plan: Option<&str>) -> String {
        let name = copy::name(self.provider);
        match (self.step, install_command(self.provider)) {
            (Step::Install, Some(_)) => "Run this in a terminal. It takes about a minute; this sheet moves on by itself.".to_owned(),
            (Step::Install, None) => format!("Install {name} from {}, then come back; this sheet moves on by itself.", install_page(self.provider)),
            (Step::SignIn, _) => format!("Run this, and your browser opens to {}. Sign in there; this sheet moves on by itself.", site(self.provider)),
            (Step::Key, _) => format!("{name} has no sign-in. Make an API key at platform.deepseek.com › API keys."),
            (Step::Ready, _) => match (plan, key_only(self.provider)) {
                (_, true) => format!("Your key works. Auto can now send turns to {name}."),
                (Some(plan), false) => format!("Signed in as {} {plan}. Auto can now send turns to {name}.", site(self.provider)),
                (None, false) => format!("Signed in. Auto can now send turns to {name}."),
            },
        }
    }

    /// The command to copy for the step open, if there is one.
    pub fn command(&self) -> Option<&'static str> {
        match self.step {
            Step::Install => install_command(self.provider),
            Step::SignIn => sign_in_command(self.provider),
            Step::Key => Some(key_line(self.provider)),
            Step::Ready => None,
        }
    }

    /// The other way to sign in, under a rule: the question and its command.
    pub fn fallback(&self) -> Option<(&'static str, &'static str)> {
        match (self.step, self.provider) {
            (Step::SignIn, ProviderKey::Codex) => Some(("No browser on this machine?", "codex login --device-auth")),
            _ => None,
        }
    }

    /// The install step's quiet line above the live one: what the last look found.
    pub fn found(&self) -> Option<String> {
        let command = text::provider_name(self.provider).to_lowercase();
        match (self.step, self.phase) {
            (Step::Install, Phase::Still) => Some(format!("{command} still isn't on your PATH.")),
            (Step::Install, _) => Some(format!("{command} isn't on your PATH yet.")),
            _ => None,
        }
    }

    /// The live line with its dot ("● Waiting for you to sign in…"), when the step waits.
    pub fn progress(&self) -> Option<String> {
        let name = copy::name(self.provider);
        Some(match (self.step, self.phase) {
            (Step::Ready, _) | (Step::Key, Phase::Waiting | Phase::Refused) => return None,
            (_, Phase::Checking) => format!("Checking {name}…"),
            (Step::Install, Phase::Still) => "Check the terminal for errors.".to_owned(),
            (Step::Install, _) => "Waiting for the install…".to_owned(),
            (Step::SignIn, Phase::Still) => "Still signed out. Finish in the browser, then check again.".to_owned(),
            (Step::SignIn, _) => "Waiting for you to sign in…".to_owned(),
            (Step::Key, _) => format!("{name} doesn't see a key yet. Save the file, then check again."),
        })
    }

    /// The refusal under the key's line, in the alert colour.
    pub fn refusal(&self) -> Option<String> {
        (self.phase == Phase::Refused).then(|| format!("{} refused this key. Check it was copied whole.", copy::name(self.provider)))
    }

    /// The quiet line under the key's line: where the key lives.
    pub fn key_note(&self) -> Option<String> {
        (self.step == Step::Key).then(|| format!("Add this line to {ENV_FILE}, then check. Flashboard never keeps the key."))
    }

    /// The words of `action` on this sheet.
    pub fn label(&self, action: Action) -> String {
        match action {
            Action::CheckAgain if self.phase == Phase::Checking => "Checking…".to_owned(),
            Action::CheckAgain if self.step == Step::Key => "Check key".to_owned(),
            Action::CheckAgain => "Check again".to_owned(),
            Action::Cancel => "Cancel".to_owned(),
            Action::Done => "Done".to_owned(),
            Action::ShowOnUsage => format!("Show {} on Usage", copy::name(self.provider)),
        }
    }
}

/// The ready card's two lines: "Codex · Plus" and its first meter ("5-hour window · 0% used").
pub fn ready_card(provider: ProviderKey, reading: Option<&ReadingView>) -> (String, String, u16) {
    let name = copy::name(provider);
    let plan = reading.and_then(|r| r.plan.as_ref()).map(|label| text::plan_name(label.as_str()));
    let title = match plan {
        Some(plan) => format!("{name} · {plan}"),
        None => name.to_owned(),
    };
    let (line, used_bp) = match reading.and_then(|r| r.meters.first()) {
        Some(MeterView::Window { window, used_bp, .. }) => (
            format!("{} window · {} used", text::window_name(window), text::percent(Percent::from_basis_points(u32::from(*used_bp)))),
            *used_bp,
        ),
        Some(MeterView::Balance { total_micros, currency, .. }) => (format!("Balance {}", text::money(*total_micros, *currency)), 0),
        None => ("No reading yet".to_owned(), 0),
    };
    (title, line, used_bp)
}

/// How many of the ready card's 25 dots are full for `used_bp` (rounded up, so any use shows).
pub fn full_dots(used_bp: u16) -> usize {
    usize::from(used_bp.min(10_000)).div_ceil(400)
}

/// The command that installs `provider`'s CLI, where one is known.
pub fn install_command(provider: ProviderKey) -> Option<&'static str> {
    match provider {
        ProviderKey::Claude => Some("npm i -g @anthropic-ai/claude-code"),
        ProviderKey::Codex => Some("npm i -g @openai/codex"),
        ProviderKey::DeepSeek | ProviderKey::Antigravity | ProviderKey::Grok => None,
    }
}

/// Where to install `provider` from when there is no command.
fn install_page(provider: ProviderKey) -> &'static str {
    match provider {
        ProviderKey::Antigravity => "Google's Antigravity page (it brings agy)",
        _ => "its install page",
    }
}

/// The command that signs in to `provider`: the usage service's, else the CLI itself, which
/// asks to sign in on first run.
pub fn sign_in_command(provider: ProviderKey) -> Option<&'static str> {
    copy::login_command(provider).or(match provider {
        ProviderKey::Antigravity => Some("agy"),
        ProviderKey::Grok => Some("grok"),
        ProviderKey::Claude | ProviderKey::Codex | ProviderKey::DeepSeek => None,
    })
}

/// The line to add to the env file (the key itself is pasted after the `=`).
fn key_line(provider: ProviderKey) -> &'static str {
    match provider {
        ProviderKey::DeepSeek => "DEEPSEEK_API_KEY=",
        _ => "",
    }
}

/// Whose sign-in page the browser opens to.
fn site(provider: ProviderKey) -> &'static str {
    match provider {
        ProviderKey::Claude => "Claude",
        ProviderKey::Codex => "ChatGPT",
        ProviderKey::Antigravity => "Google",
        ProviderKey::Grok => "xAI",
        ProviderKey::DeepSeek => "DeepSeek",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODEX: ProviderKey = ProviderKey::Codex;

    #[test]
    fn opens_at_the_step_that_is_missing() {
        assert_eq!(Sheet::open(CODEX, Standing::Needs(Need::Install)).step, Step::Install);
        assert_eq!(Sheet::open(CODEX, Standing::Needs(Need::SignIn)).step, Step::SignIn);
        assert_eq!(Sheet::open(CODEX, Standing::Ready).step, Step::Ready);
        let refused = Sheet::open(ProviderKey::DeepSeek, Standing::Needs(Need::KeyRefused));
        assert_eq!((refused.step, refused.phase), (Step::Key, Phase::Refused));
        assert_eq!(Sheet::open(ProviderKey::DeepSeek, Standing::Unknown).step, Step::Key);
    }

    #[test]
    fn moves_on_when_the_service_sees_the_change() {
        let sheet = Sheet::open(CODEX, Standing::Needs(Need::Install)).check();
        assert_eq!(sheet.phase, Phase::Checking);
        let sheet = sheet.observe(Standing::Needs(Need::SignIn));
        assert_eq!((sheet.step, sheet.phase), (Step::SignIn, Phase::Waiting));
        assert_eq!(sheet.observe(Standing::Unknown), sheet);
        let ready = sheet.observe(Standing::Ready);
        assert_eq!(ready.step, Step::Ready);
        assert_eq!(ready.check(), ready);
    }

    #[test]
    fn says_so_when_a_check_finds_nothing_new() {
        let sheet = Sheet::open(CODEX, Standing::Needs(Need::SignIn));
        assert_eq!(sheet.observe(Standing::Needs(Need::SignIn)).phase, Phase::Waiting);
        let still = sheet.check().observe(Standing::Needs(Need::SignIn));
        assert_eq!(still.phase, Phase::Still);
        assert_eq!(sheet.check().settle(Standing::Unknown).phase, Phase::Still);
        assert_eq!(sheet.check().settle(Standing::Ready).step, Step::Ready);
        assert!(still.progress().is_some_and(|line| line.starts_with("Still signed out")));
        let key = Sheet::open(ProviderKey::DeepSeek, Standing::Needs(Need::Key)).check();
        assert_eq!(key.observe(Standing::Needs(Need::KeyRefused)).phase, Phase::Refused);
    }

    #[test]
    fn the_strip_marks_steps_behind_and_ahead() {
        let sheet = Sheet::open(CODEX, Standing::Needs(Need::SignIn));
        let marks: Vec<_> = sheet.steps().iter().map(|s| sheet.mark(*s)).collect();
        assert_eq!(marks, [Mark::Done, Mark::Current, Mark::Ahead]);
        assert!(Sheet::open(ProviderKey::DeepSeek, Standing::Needs(Need::Key)).steps().is_empty());
    }

    #[test]
    fn every_step_speaks_plainly() {
        let install = Sheet::open(CODEX, Standing::Needs(Need::Install));
        assert_eq!((install.kicker().as_str(), install.title().as_str()), ("Set up Codex", "Install Codex"));
        assert_eq!(install.command(), Some("npm i -g @openai/codex"));
        assert_eq!(install.progress().as_deref(), Some("Waiting for the install…"));
        assert_eq!(install.found().as_deref(), Some("codex isn't on your PATH yet."));
        let sign_in = Sheet::open(CODEX, Standing::Needs(Need::SignIn));
        assert_eq!(sign_in.command(), Some("codex login"));
        assert_eq!(sign_in.fallback().map(|f| f.1), Some("codex login --device-auth"));
        let ready = Sheet::open(CODEX, Standing::Ready);
        assert_eq!(ready.body(Some("Plus")), "Signed in as ChatGPT Plus. Auto can now send turns to Codex.");
        assert_eq!(ready.label(ready.actions()[1].0), "Done");
        assert_eq!(sign_in.actions(), [(Action::CheckAgain, false), (Action::Cancel, false)]);
        let key = Sheet::open(ProviderKey::DeepSeek, Standing::Needs(Need::KeyRefused));
        assert_eq!(key.title(), "Add your DeepSeek key");
        assert_eq!(key.refusal().as_deref(), Some("DeepSeek refused this key. Check it was copied whole."));
        assert_eq!(key.label(Action::CheckAgain), "Check key");
        assert_eq!(Sheet::open(ProviderKey::Antigravity, Standing::Needs(Need::SignIn)).command(), Some("agy"));
    }

    #[test]
    fn standing_reads_the_service() {
        let unavailable = |reason| UsageView::Unavailable { reason };
        assert_eq!(standing(CODEX, &unavailable(Unavailable::NotInstalled)), Standing::Needs(Need::Install));
        assert_eq!(standing(CODEX, &unavailable(Unavailable::Unauthorized)), Standing::Needs(Need::SignIn));
        assert_eq!(standing(ProviderKey::DeepSeek, &unavailable(Unavailable::Unauthorized)), Standing::Needs(Need::KeyRefused));
        assert_eq!(standing(ProviderKey::DeepSeek, &UsageView::NotConfigured { setup: Setup::AddDeepSeekKey }), Standing::Needs(Need::Key));
        assert_eq!(standing(CODEX, &unavailable(Unavailable::Offline)), Standing::Unknown);
        assert_eq!(Need::KeyRefused.fix(), "Replace key");
    }

    #[test]
    fn the_ready_card_counts_its_dots() {
        assert_eq!((full_dots(0), full_dots(1), full_dots(10_000), full_dots(u16::MAX)), (0, 1, 25, 25));
        let (title, line, _) = ready_card(CODEX, None);
        assert_eq!((title.as_str(), line.as_str()), ("Codex", "No reading yet"));
    }
}
