//! The reroute note: when a model answers that its own environment stopped it, the turn goes to
//! the next model, and the transcript says so in one quiet row (no alert colour: nothing failed
//! that you need to fix). The words come from the detector's kind.

/// Why the first model could not do the turn, from the detector's kind.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Cause {
    /// No network in its sandbox.
    NoNetwork,
    /// A write outside its sandbox was blocked.
    WriteBlocked,
    /// A tool call needed an approval it couldn't ask for.
    UnapprovedTool,
    /// A tool it needs is missing from its sandbox.
    MissingTool(String),
    /// The gateway was overloaded for this model.
    Overloaded,
}

impl Cause {
    /// The cause in a few words, naming the provider `who` ("Codex").
    pub fn words(&self, who: &str) -> String {
        match self {
            Self::NoNetwork => format!("{who}'s sandbox has no network here"),
            Self::WriteBlocked => format!("{who} couldn't write outside its sandbox"),
            Self::UnapprovedTool => format!("{who}'s tool call needed an approval it couldn't ask for"),
            Self::MissingTool(tool) => format!("{who} doesn't have {tool} in its sandbox"),
            Self::Overloaded => format!("{who} was overloaded"),
        }
    }
}

/// What the first model said before it was set aside, for the curious.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SetAside {
    /// "CODEX · GPT-6.1-SOL · 2:18 PM · SET ASIDE".
    pub label: String,
    /// What it said.
    pub text: String,
}

/// Who answered in the end.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Then {
    /// The next provider took the turn ("Claude").
    TookOver(String),
    /// Another model of the same provider answered (overload: "Sonnet" then "Opus").
    SameProvider {
        /// The model that was overloaded.
        from: String,
        /// The model that answered.
        to: String,
    },
    /// The session is set to this provider only, so its answer stands.
    PinnedOnly,
    /// Nobody else could take it: "Claude and Antigravity are at their limits until 4:10 PM".
    Nobody(String),
    /// The next provider failed too, so the first answer stands after all.
    NextFailed(String),
}

/// A way forward offered under an answer that stands: try the turn on another provider, or run
/// the command yourself.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Offer {
    /// The provider to try ("Claude").
    pub provider: String,
    /// A command to copy, when the answer names one.
    pub command: Option<String>,
}

/// One reroute, as the note row says it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Reroute {
    /// The provider that was set aside ("Codex").
    pub from: String,
    /// The cause.
    pub cause: Cause,
    /// What came of it.
    pub then: Then,
    /// The set-aside answer, when it is shown behind "What Codex said".
    pub aside: Option<SetAside>,
    /// How long the first model worked before it was set aside.
    pub spent: std::time::Duration,
    /// The way forward, when the first answer stands.
    pub offer: Option<Offer>,
}

impl Reroute {
    /// A reroute away from `from` for `cause`, ending as `then`.
    pub fn new(from: impl Into<String>, cause: Cause, then: Then) -> Self {
        Self { from: from.into(), cause, then, aside: None, spent: std::time::Duration::ZERO, offer: None }
    }

    /// With the set-aside answer kept behind "What … said".
    pub fn with_aside(mut self, aside: SetAside) -> Self {
        self.aside = Some(aside);
        self
    }

    /// With how long the first model worked.
    pub fn with_spent(mut self, spent: std::time::Duration) -> Self {
        self.spent = spent;
        self
    }

    /// With a way forward under the standing answer.
    pub fn with_offer(mut self, offer: Offer) -> Self {
        self.offer = Some(offer);
        self
    }

    /// The closing line's split of the time when another provider took over: "Codex 9s,
    /// Claude 43s", given how long the whole turn worked.
    pub fn split(&self, worked: std::time::Duration) -> Option<String> {
        let Then::TookOver(to) = &self.then else { return None };
        let rest = worked.saturating_sub(self.spent);
        Some(format!("{} {}, {} {}", self.from, super::transcript::elapsed(self.spent), to, super::transcript::elapsed(rest)))
    }

    /// The note's sentence.
    pub fn note(&self) -> String {
        let cause = self.cause.words(&self.from);
        match &self.then {
            Then::TookOver(to) => format!("{cause}, so {to} took the turn."),
            Then::SameProvider { from, to } => format!("{from} was overloaded, so {to} answered. Same turn, same session."),
            Then::PinnedOnly => format!("{cause}. This session is set to {} only, so this is its answer.", self.from),
            Then::Nobody(why) => format!("{cause}. {why}, so this is {}'s answer.", self.from),
            Then::NextFailed(next) => format!("{next} stopped answering, so this is {}'s answer after all. {}.", self.from, self.cause.fact(&self.from)),
        }
    }

    /// The link that opens the set-aside answer ("What Codex said"), when there is one.
    pub fn more(&self) -> Option<String> {
        self.aside.as_ref().map(|_| format!("What {} said", self.from))
    }

    /// Whether the first answer is the one shown (nobody else took the turn).
    pub fn first_answer_stands(&self) -> bool {
        matches!(self.then, Then::PinnedOnly | Then::Nobody(_) | Then::NextFailed(_))
    }
}

impl Cause {
    /// The cause as a plain fact for a sentence that follows another ("Its sandbox has no network here").
    fn fact(&self, who: &str) -> String {
        match self {
            Self::NoNetwork => "Its sandbox has no network here".to_owned(),
            Self::WriteBlocked => "It couldn't write outside its sandbox".to_owned(),
            Self::UnapprovedTool => "Its tool call needed an approval it couldn't ask for".to_owned(),
            Self::MissingTool(tool) => format!("It doesn't have {tool} in its sandbox"),
            Self::Overloaded => format!("{who} was overloaded"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reroute(cause: Cause, then: Then) -> Reroute {
        Reroute::new("Codex", cause, then)
    }

    #[test]
    fn each_kind_says_its_cause_in_a_few_words() {
        let took = |cause| reroute(cause, Then::TookOver("Claude".into())).note();
        assert_eq!(took(Cause::NoNetwork), "Codex's sandbox has no network here, so Claude took the turn.");
        assert_eq!(took(Cause::WriteBlocked), "Codex couldn't write outside its sandbox, so Claude took the turn.");
        assert_eq!(took(Cause::MissingTool("pnpm".into())), "Codex doesn't have pnpm in its sandbox, so Claude took the turn.");
        assert_eq!(
            Reroute::new("Antigravity", Cause::UnapprovedTool, Then::TookOver("Codex".into())).note(),
            "Antigravity's tool call needed an approval it couldn't ask for, so Codex took the turn."
        );
        assert_eq!(
            Reroute::new("Claude", Cause::Overloaded, Then::SameProvider { from: "Sonnet".into(), to: "Opus".into() }).note(),
            "Sonnet was overloaded, so Opus answered. Same turn, same session."
        );
    }

    #[test]
    fn when_nobody_takes_over_the_first_answer_is_said_to_stand() {
        let pinned = reroute(Cause::NoNetwork, Then::PinnedOnly);
        assert_eq!(pinned.note(), "Codex's sandbox has no network here. This session is set to Codex only, so this is its answer.");
        assert!(pinned.first_answer_stands());
        let nobody = reroute(Cause::NoNetwork, Then::Nobody("Claude and Antigravity are at their limits until 4:10 PM".into()));
        assert_eq!(nobody.note(), "Codex's sandbox has no network here. Claude and Antigravity are at their limits until 4:10 PM, so this is Codex's answer.");
        let failed = reroute(Cause::NoNetwork, Then::NextFailed("Claude".into()));
        assert_eq!(failed.note(), "Claude stopped answering, so this is Codex's answer after all. Its sandbox has no network here.");
    }

    #[test]
    fn the_set_aside_answer_has_a_link_only_when_it_was_kept() {
        let mut note = reroute(Cause::NoNetwork, Then::TookOver("Claude".into()));
        assert_eq!(note.more(), None);
        note = note.with_aside(SetAside { label: "CODEX".into(), text: "x".into() });
        assert_eq!(note.more().as_deref(), Some("What Codex said"));
        let note = note.with_spent(std::time::Duration::from_secs(9));
        assert_eq!(note.split(std::time::Duration::from_secs(52)).as_deref(), Some("Codex 9s, Claude 43s"));
    }
}
