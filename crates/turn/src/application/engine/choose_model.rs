//! Asking routing for the one model of an attempt, or the legacy tier when routing is off.

use std::collections::{ HashMap,HashSet };

use jev_catalog::domain::model_table::{MODEL_CHEAP, MODEL_MID, MODEL_STRONG};
use jev_backend::{ProviderId};
use jev_catalog::domain::model_table as catalog;
use jev_catalog::domain::model_table::{find, ModelSpec};
use crate::application::guards::TurnFacts;
use jev_judgment::domain::want::CodeWant;
use jev_routing::domain::decide as routing;
use jev_routing::domain::decide::{NoRoute, Pin, PinOrigin, RouteInput, RoutingState, Signals};
use crate::application::judged::Judged;
use crate::domain::delivered_context::Outgoing;
use crate::domain::route_facts::RouteFacts;
use super::attempt::Chosen;
use super::{Engine, CATCH_UP_TOKENS};

/// The Claude models of the legacy (routing off) tiers, cheapest first.
pub(super) const LEGACY_TIERS: [&str; 3] = [MODEL_CHEAP, MODEL_MID, MODEL_STRONG];

/// What one route decision is made from: the request and the state it is judged against.
pub(super) struct ChooseInput<'a> {
    pub(super) judged: &'a Judged,
    pub(super) signals: Option<&'a Signals>,
    pub(super) prompt: &'a str,
    pub(super) base: &'a RoutingState,
    pub(super) excluded: &'a HashSet<(ProviderId, String)>,
    pub(super) attempts: u32,
    /// An attempt of this turn failed on the user's pin (or the pinned model is unknown to its
    /// provider): route automatically for the rest of the turn. The pin itself stays.
    pub(super) pin_released: bool,
    pub(super) now: u64,
}

impl Engine {
    /// The model for one attempt. A refusal caused by what the message asked says so.
    pub(super) fn choose(&mut self, input: ChooseInput<'_>) -> Result<Chosen, NoRoute> {
        self.choose_asked(input).map_err(|e| match (e, self.asked.describe()) {
            (NoRoute::PinUnusable { what }, Some(asked)) if self.asked.want.is_some() => {
                NoRoute::Refused { why: format!("{asked}, which cannot take this turn: {what}") }
            }
            (NoRoute::NothingUsable { task }, Some(asked)) if !self.asked.avoid.is_empty() => {
                NoRoute::Refused { why: format!("{asked}, and that leaves no usable model for {task} work") }
            }
            (e, _) => e,
        })
    }

    /// The pin this turn follows: a model the message asks for, else the `/model` or team pin.
    fn effective_pin(&self) -> (Pin, PinOrigin) {
        match self.asked.replaces(&self.pin) {
            Some(asked) => (asked, PinOrigin::User),
            None => (self.pin.clone(), self.pin_origin),
        }
    }

    /// The user's own pin (`/model` or asked for in the message) when it chose `provider` for
    /// this turn's attempt; `None` when routing chose, or a team pin did.
    pub(super) fn user_pin_on(&self, provider: ProviderId) -> Option<Pin> {
        let (pin, origin) = self.effective_pin();
        (origin == PinOrigin::User && pin.provider() == Some(provider)).then_some(pin)
    }

    fn choose_asked(&mut self, input: ChooseInput<'_>) -> Result<Chosen, NoRoute> {
        let ChooseInput { judged, signals, prompt, base, excluded, attempts, pin_released, now } = input;
        self.git_snapshot = None;
        let (pin, pin_origin) = if pin_released { (Pin::Auto, PinOrigin::User) } else { self.effective_pin() };
        if let Judged::Legacy(want) = judged {
            let claude_only = catalog::Usable::all_of([ProviderId::Claude]);
            let catch_ups = self.privacy_catch_ups(&claude_only);
            let turn = TurnFacts {
                root: &self.dir,
                prompt,
                catch_ups: &catch_ups,
                task: None,
                attached: &self.images,
                pinned: true,
                attempts,
            };
            self.guards.privacy_allows(ProviderId::Claude, &turn, now).map_err(|why| NoRoute::Refused { why })?;
            return self.legacy_choice(want, base, &pin, pin_origin, excluded);
        }
        let required: Vec<_> = (self.mcp_discovery)(&self.dir).into_iter().filter(|s| s.mentioned(prompt)).collect();
        let usable = self.runtime.usable(now).without(excluded)
            .filter(|provider, model| !self.asked.rules_out(provider, model) && required.iter().all(|s| s.providers.contains(&provider)));
        if usable.is_empty() && !required.is_empty() {
            return Err(NoRoute::Refused { why: format!("no available provider is configured for the required MCP server(s): {} (see /mcp)",
                required.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(", ")) });
        }
        if pin_origin == PinOrigin::User {
            let pinned = pin.provider();
            if let Some((p, why)) = pinned.and_then(|p| Some((p, self.runtime.exclusion(p, now)?))) {
                return Err(NoRoute::PinUnusable { what: format!("pinned provider {p} cannot be used: {why}") });
            }
            if let Some(steered) = base.steered_off.filter(|p| pinned == Some(*p)) {
                return Err(NoRoute::PinUnusable {
                    what: format!(
                        "pinned {steered} was rerouted by its backend (the AI Controller served a different model); /model {} again to retry it, or use /model auto or pick another provider",
                        pin
                    ),
                });
            }
        }
        let team_pin_reachable = match (&pin, pin_origin) {
            (Pin::Provider(p), PinOrigin::Team) => usable.has_provider(*p).then_some(*p),
            (Pin::Model(p, id), PinOrigin::Team) => {
                catalog::find(*p, id).is_some_and(|spec| usable.contains(spec)).then_some(*p)
            }
            _ => None,
        };
        let team_pin_failed = attempts > 0 && team_pin_reachable.is_none() && pin_origin == PinOrigin::Team && !matches!(pin, Pin::Auto);
        let catch_ups = self.privacy_catch_ups(&usable);
        let turn = TurnFacts {
            root: &self.dir,
            prompt,
            catch_ups: &catch_ups,
            task: signals.map(|s| s.task),
            attached: &self.images,
            pinned: !matches!(pin, Pin::Auto) && pin_origin == PinOrigin::User,
            attempts,
        };
        self.guards.set_fundings(self.runtime.fundings.clone());
        let restricted = self.guards.restrict(&usable, &turn).map_err(|why| NoRoute::Refused { why })?;
        if attempts == 0 {
            self.guards.audit_blocked(&restricted.blocked, now);
        }
        let (usable, rule_notes) = (restricted.usable, restricted.notes);
        let context_tokens = (self.sessions.context_tokens_estimate() as u64).max(self.last_context_tokens);
        let reserves = self.outgoing_reserves(&usable, prompt, context_tokens);
        let usable = usable.with_reserves(reserves);
        let plan = |p: ProviderId| self.runtime.plan_utilization(p);
        let input = RouteInput {
            signals,
            prompt_words: prompt.split_whitespace().count(),
            pin: &pin,
            usable: &usable,
            allow: &self.runtime.allow,
            overrides: &self.runtime.overrides,
            context_tokens,
            plan_utilization: &plan,
            now_ms: now,
            records: (self.quality.learn && !self.quality.records.is_empty()).then_some(&self.quality.records),
            video: routing::situation::mentions_video(prompt),
        };
        let mut state = base.clone();
        if
            state.warm
                .as_ref()
                .is_some_and(|w| w.backend != self.runtime.fundings.identity(w.provider))
        {
            state.warm = None;
        }
        let (decision, input, team_note) = match team_pin_reachable {
            Some(p) if !usable.has_provider(p) => {
                let note = format!("{} pin to {pin} skipped: your routing rules exclude {p}", crate::application::team_rules::FILE);
                let auto = RouteInput { pin: &Pin::Auto, ..input };
                (routing::decide(&mut state, &auto)?, auto, Some(note))
            }
            Some(_) => match routing::decide(&mut state, &input) {
                Err(NoRoute::PinUnusable { what }) => {
                    state = base.clone();
                    let auto = RouteInput { pin: &Pin::Auto, ..input };
                    (routing::decide(&mut state, &auto)?, auto, Some(format!("{} pin skipped: {what}", crate::application::team_rules::FILE)))
                }
                decided => (decided?, input, Some(format!("pinned by {}", crate::application::team_rules::FILE))),
            },
            None if team_pin_failed => {
                let note = format!("{} pin to {pin} skipped: it failed this turn", crate::application::team_rules::FILE);
                let auto = RouteInput { pin: &Pin::Auto, ..input };
                (routing::decide(&mut state, &auto)?, auto, Some(note))
            }
            None => (routing::decide(&mut state, &input)?, input, None),
        };
        let outcome = self.plan_orchestration(signals, &decision, &input, base);
        let team = self.team_score(signals, &decision, &outcome);
        let (spec, reason, mcp) = self.apply_orchestration(outcome, &decision);
        let mcp_note = (!required.is_empty()).then(|| format!("MCP: {}", required.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(", ")));
        let notes: Vec<String> = self.asked.describe().into_iter().chain(team_note).chain(rule_notes).chain(mcp_note).collect();
        let reason = if notes.is_empty() { reason } else { format!("{reason}; {}", notes.join("; ")) };
        let facts = RouteFacts {
            provider: spec.provider.to_string(),
            model: spec.id.to_string(),
            task: decision.task.to_string(),
            reason: reason.clone(),
            switched_provider: decision.switched_provider,
            dropped_tier: decision.dropped_tier,
            team,
        };
        Ok(Chosen { spec, reason, facts, state, legacy_tier: None, mcp })
    }

    /// Per usable provider, the tokens its request adds to the session's size `shared_tokens`
    /// (see [`Outgoing::reserve`]), counted at that provider's own characters per token.
    pub(super) fn outgoing_reserves(
        &self,
        usable: &catalog::Usable,
        prompt: &str,
        shared_tokens: u64
    ) -> HashMap<ProviderId, u64> {
        let session_chars = self.sessions.context_chars();
        let prompt_chars = prompt.chars().count();
        jev_shared::ALL_PROVIDERS
            .into_iter()
            .filter(|p| usable.has_provider(*p))
            .map(|p| {
                let request = Outgoing {
                    session_chars,
                    shared_tokens,
                    prompt_chars,
                    catch_up: self.sessions.missed_turns(p) > 0,
                };
                (p, request.reserve(self.ratios.get(p)))
            })
            .collect()
    }

    /// What each usable provider that is behind would be caught up with (the same text
    /// prompt_for sends, git status included), for the privacy check; only worth building
    /// when a rule could match it. The git status it read is kept, so what was checked is
    /// what is sent.
    fn privacy_catch_ups(&mut self, usable: &catalog::Usable) -> Vec<(ProviderId, String)> {
        if self.guards.privacy.rule_count() == 0 {
            return Vec::new();
        }
        let behind: Vec<ProviderId> =
            jev_shared::ALL_PROVIDERS.into_iter().filter(|p| self.sessions.missed_turns(*p) > 0 && usable.has_provider(*p)).collect();
        if behind.is_empty() {
            return Vec::new();
        }
        let git = (self.git_status)(&self.dir);
        let catch_ups = behind.into_iter().filter_map(|p| self.sessions.catch_up(p, &git, CATCH_UP_TOKENS).map(|t| (p, t))).collect();
        self.git_snapshot = Some(git);
        catch_ups
    }

    /// Routing off: Claude only, a `/model` pin of a Claude model or else the
    /// upgrade-now, downgrade-slowly tier rule. Availability is not consulted; this is
    /// the old behaviour on purpose. A tier that failed this turn (`excluded`) is replaced by
    /// the next one up, then down, never Haiku unless it was chosen; with none left, nothing is
    /// usable (with no judged task: routing off does not judge one).
    fn legacy_choice(&mut self, want: &CodeWant, base: &RoutingState, pin: &Pin, origin: PinOrigin, excluded: &HashSet<(ProviderId, String)>) -> Result<Chosen, NoRoute> {
        let ignored = match pin {
            Pin::Provider(p) | Pin::Model(p, _) if *p != ProviderId::Claude => {
                format!(" (pin {pin} ignored: routing is off, claude only)")
            }
            _ => String::new(),
        };
        let pinned = match pin {
            Pin::Model(ProviderId::Claude, id) => find(ProviderId::Claude, id),
            _ => None,
        };
        let (spec, why) = match pinned {
            Some(spec) => match origin {
                PinOrigin::User if self.asked.want.is_some() => (spec, "asked for in your message".to_string()),
                PinOrigin::User => (spec, "pinned with /model".to_string()),
                PinOrigin::Team => (spec, format!("pinned by {}", crate::application::team_rules::FILE)),
            },
            None => {
                let (tier, why) = self.sticky.decide(want, self.downgrade_after);
                (legacy_spec(tier), why)
            }
        };
        let spec = if self.asked.rules_out(spec.provider, spec.id) {
            (0..LEGACY_TIERS.len())
                .rev()
                .map(legacy_spec)
                .find(|s| !self.asked.rules_out(s.provider, s.id))
                .ok_or_else(|| NoRoute::Refused { why: "your message rules out claude, and routing is off (claude only)".into() })?
        } else {
            spec
        };
        let failed = |s: &ModelSpec| excluded.contains(&(s.provider, s.id.to_string()));
        let spec = if failed(spec) {
            let at = LEGACY_TIERS.iter().position(|id| *id == spec.id).unwrap_or(1);
            (at..LEGACY_TIERS.len())
                .chain((1..at).rev())
                .map(legacy_spec)
                .find(|s| !failed(s) && !self.asked.rules_out(s.provider, s.id))
                .ok_or(NoRoute::NothingUsable { task: catalog::TaskType::Unclear })?
        } else {
            spec
        };
        let legacy_tier = LEGACY_TIERS.iter().position(|id| *id == spec.id);
        let asked = self.asked.describe().map(|a| format!("; {a}")).unwrap_or_default();
        let reason = format!("{} {} — {why}{ignored}{asked}", spec.provider, spec.id);
        let facts = RouteFacts {
            provider: spec.provider.to_string(),
            model: spec.id.to_string(),
            reason: reason.clone(),
            ..RouteFacts::default()
        };
        Ok(Chosen { spec, reason, facts, state: base.clone(), legacy_tier, mcp: None })
    }

}

pub(super) fn legacy_spec(tier: usize) -> &'static ModelSpec {
    let id = LEGACY_TIERS[tier.min(LEGACY_TIERS.len() - 1)];
    find(ProviderId::Claude, id).expect("legacy tiers are catalog models")
}
