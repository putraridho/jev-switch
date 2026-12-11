//! Asking routing for the one model of an attempt, or the legacy tier when routing is off.

use std::collections::{ HashMap,HashSet };

use jev_catalog::domain::model_table::{MODEL_CHEAP, MODEL_MID, MODEL_STRONG};
use jev_backend::{ProviderId};
use jev_catalog::domain::model_table as catalog;
use jev_catalog::domain::model_table::{find, ModelSpec, TaskType};
use crate::application::guards::TurnFacts;
use jev_judgment::domain::want::CodeWant;
use jev_routing::domain::decide as routing;
use jev_routing::domain::decide::{NoRoute, Pin, PinOrigin, RouteDecision, RouteInput, RoutingState, SignalSource, Signals};
use jev_routing::domain::prompt_route::named;
use crate::application::judged::Judged;
use crate::domain::delivered_context::Outgoing;
use crate::domain::route_facts::RouteFacts;
use super::attempt::Chosen;
use super::{Engine, CATCH_UP_TOKENS};

/// The Claude models of the legacy (routing off) tiers, cheapest first.
pub(super) const LEGACY_TIERS: [&str; 3] = [MODEL_CHEAP, MODEL_MID, MODEL_STRONG];

/// What one route decision is made from: the request and the state it is judged against.
#[derive(Clone, Copy)]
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
    /// How the last attempt failed (`codex failed (network)`), when one did.
    pub(super) failed: Option<&'a str>,
    pub(super) now: u64,
}

impl Engine {
    /// The model for one attempt. A model the person asked for that cannot take the turn is
    /// said so, and the turn routes automatically among what was not ruled out; what was
    /// ruled out is never used, and when nothing else is left the refusal says so.
    pub(super) fn choose(&mut self, input: ChooseInput<'_>) -> Result<Chosen, NoRoute> {
        let chosen = match self.choose_asked(input, None) {
            Err(NoRoute::PinUnusable { what }) if self.asks_pin().is_some() => {
                let want = self.asks_pin().map(|w| named(&w)).unwrap_or_default();
                let note = format!("{want} can't take this turn ({}): routing automatically", plain_reason(&what));
                self.choose_asked(input, Some(note))
            }
            chosen => chosen,
        };
        chosen.map_err(|e| match (e, self.asked.avoid_summary()) {
            (NoRoute::NothingUsable { task }, Some(avoided)) => NoRoute::Asked { why: format!("{avoided}, and nothing else can take this {task} turn") },
            (e, _) => e,
        })
    }

    /// Whether `provider` can reach the session's other repositories; every provider can
    /// when there are none.
    fn reaches_session_dirs(&self, provider: ProviderId) -> bool {
        self.session_dirs.is_empty() || (self.backend_factory)(provider).reaches_extra_dirs()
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

    /// The target the asks put in place of the `/model` or team pin, if any.
    pub(super) fn asks_pin(&self) -> Option<Pin> {
        self.asked.want().and(self.asked.replaces(&self.pin))
    }

    /// One route decision. `set_aside` says why the target asked for cannot take the turn,
    /// which then routes automatically.
    fn choose_asked(&mut self, input: ChooseInput<'_>, set_aside: Option<String>) -> Result<Chosen, NoRoute> {
        let ChooseInput { judged, signals, prompt, base, excluded, attempts, pin_released, failed, now } = input;
        self.git_snapshot = None;
        let asks_pin = self.asks_pin();
        let after_failure = failed.filter(|_| asks_pin.is_some() && pin_released);
        let routes_itself = pin_released || set_aside.is_some();
        let (pin, pin_origin) = if routes_itself { (Pin::Auto, PinOrigin::User) } else { self.effective_pin() };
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
        let usable = self.runtime.usable(now).without(excluded).filter(|provider, model| !self.asked.rules_out(provider, model) && self.reaches_session_dirs(provider));
        let named_servers = crate::domain::mcp_access::named_in((self.mcp_discovery)(&self.dir), prompt);
        self.named_mcp = named_servers.iter().map(|s| s.name.clone()).collect();
        let user_pinned = pin_origin == PinOrigin::User && !matches!(pin, Pin::Auto);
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
            task: signals.filter(|s| s.source == SignalSource::Jev).map(|s| s.task),
            attached: &self.images,
            pinned: !matches!(pin, Pin::Auto) && pin_origin == PinOrigin::User,
            attempts,
        };
        self.guards.set_fundings(self.runtime.fundings.clone());
        let restricted = self.guards.restrict(&usable, &turn).map_err(|why| NoRoute::Refused { why })?;
        if let Some((p, why)) = asks_pin.as_ref().filter(|_| !routes_itself).and_then(Pin::provider).and_then(|p| restricted.blocked.iter().find(|(b, _)| *b == p)) {
            return Err(NoRoute::PinUnusable { what: format!("your privacy rules keep this turn from {p}: {why}") });
        }
        if attempts == 0 {
            self.guards.audit_blocked(&restricted.blocked, now);
        }
        let (usable, rule_notes) = (restricted.usable, restricted.notes);
        let context_tokens = (self.sessions.context_tokens_estimate() as u64).max(self.last_context_tokens);
        let reserves = self.outgoing_reserves(&usable, prompt, context_tokens);
        let usable = usable.with_reserves(reserves);
        let mcp_preferred = (!named_servers.is_empty()).then(|| {
            usable.filter(|provider, _| named_servers.iter().all(|server| server.providers.contains(&provider)))
        });
        let preferred = mcp_preferred.as_ref().filter(|models| !models.is_empty());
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
            records: self.quality.learn.then(|| &self.quality.past.get().records).filter(|r| !r.is_empty()),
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
                let (decision, input) = decide_preferring_mcp(&mut state, auto, preferred)?;
                (decision, input, Some(note))
            }
            Some(_) => match routing::decide(&mut state, &input) {
                Err(NoRoute::PinUnusable { what }) => {
                    state = base.clone();
                    let auto = RouteInput { pin: &Pin::Auto, ..input };
                    let (decision, input) = decide_preferring_mcp(&mut state, auto, preferred)?;
                    (decision, input, Some(format!("{} pin skipped: {what}", crate::application::team_rules::FILE)))
                }
                decided => (decided?, input, Some(format!("pinned by {}", crate::application::team_rules::FILE))),
            },
            None if team_pin_failed => {
                let note = format!("{} pin to {pin} skipped: it failed this turn", crate::application::team_rules::FILE);
                let auto = RouteInput { pin: &Pin::Auto, ..input };
                let (decision, input) = decide_preferring_mcp(&mut state, auto, preferred)?;
                (decision, input, Some(note))
            }
            None => {
                let (decision, input) = decide_preferring_mcp(&mut state, input, preferred)?;
                (decision, input, None)
            }
        };
        let outcome = self.plan_orchestration(signals, &decision, &input, base);
        let team = self.team_score(signals, &decision, &outcome);
        let (spec, reason, mcp) = self.apply_orchestration(outcome, &decision);
        let mcp_note = mcp_preferred.as_ref().map(|preferred| {
            let names = self.named_mcp.join(", ");
            if !matches!(input.pin, Pin::Auto) {
                let kept = if user_pinned { "your pin kept" } else { "team pin kept" };
                format!("MCP: {names} ({kept})")
            } else if preferred.contains(spec) {
                format!("MCP: {names}")
            } else {
                format!("MCP: no eligible provider is configured for {names}; routing normally")
            }
        });
        let intent = match (&set_aside, after_failure) {
            (Some(note), _) => std::iter::once(note.clone()).chain(self.asked.avoid_clauses()).collect(),
            (None, Some(failed)) => std::iter::once(format!("{failed}: continuing on {}", spec.id)).chain(self.asked.avoid_clauses()).collect(),
            (None, None) => self.asked.clauses(),
        };
        let notes: Vec<String> = team_note.into_iter().chain(rule_notes).chain(mcp_note).collect();
        let reason = if notes.is_empty() { reason } else { format!("{reason}; {}", notes.join("; ")) };
        let reason = asked_first(&reason, &intent);
        let facts = RouteFacts {
            provider: spec.provider.to_string(),
            model: spec.id.to_string(),
            task: learned_task(decision.task, signals).to_string(),
            reason: reason.clone(),
            switched_provider: decision.switched_provider,
            dropped_tier: decision.dropped_tier,
            team,
        };
        Ok(Chosen { spec, reason, facts, state, legacy_tier: None, mcp, notice: set_aside.filter(|_| attempts == 0) })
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
                PinOrigin::User if self.asked.want().is_some() => (spec, "asked for in your message".to_string()),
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
                .ok_or_else(|| NoRoute::Asked { why: format!("{}, and routing is off (claude only)", self.asked.avoid_summary().unwrap_or_default()) })?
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
        let asked: String = self.asked.clauses().iter().map(|c| format!("; {c}")).collect();
        let reason = format!("{} {} — {why}{ignored}{asked}", spec.provider, spec.id);
        let facts = RouteFacts {
            provider: spec.provider.to_string(),
            model: spec.id.to_string(),
            reason: reason.clone(),
            ..RouteFacts::default()
        };
        Ok(Chosen { spec, reason, facts, state: base.clone(), legacy_tier, mcp: None, notice: None })
    }

}

/// The reason with what the person asked right after its first clause (the task), so the
/// route line shows it even when the rest is cut to the terminal's width.
fn asked_first(reason: &str, asked: &[String]) -> String {
    if asked.is_empty() {
        return reason.to_string();
    }
    let (head, tail) = reason.split_once("; ").map_or((reason, None), |(head, tail)| (head, Some(tail)));
    [head.to_string()].into_iter().chain(asked.iter().cloned()).chain(tail.map(str::to_string)).collect::<Vec<_>>().join("; ")
}

/// Why a pin cannot run, without the words for a `/model` pin: `pinned provider codex
/// cannot be used: not logged in` becomes `not logged in`. One clause of the route line,
/// so it holds no `; `.
fn plain_reason(what: &str) -> String {
    let reason = what.split_once("cannot be used: ").map_or(what, |(_, why)| why);
    reason.strip_prefix("pinned ").unwrap_or(reason).replace("; ", ", ")
}

pub(super) fn legacy_spec(tier: usize) -> &'static ModelSpec {
    let id = LEGACY_TIERS[tier.min(LEGACY_TIERS.len() - 1)];
    find(ProviderId::Claude, id).expect("legacy tiers are catalog models")
}

/// The task a turn is filed under for learned routing: a keyword guess from the local rules is
/// filed as Unclear, as a turn without Jev always was, so it never counts as Jev's evidence. The
/// security rule is a hard rule, not a guess, and keeps its label.
fn learned_task(task: TaskType, signals: Option<&Signals>) -> TaskType {
    match signals {
        Some(s) if s.source == SignalSource::LocalRules && task != TaskType::Security => TaskType::Unclear,
        _ => task,
    }
}

/// An MCP preference only narrows automatic routing when the preferred models can actually
/// serve the turn. Use the full eligible pool otherwise, without changing the routing state.
fn decide_preferring_mcp<'a>(
    state: &mut RoutingState,
    input: RouteInput<'a>,
    preferred: Option<&'a catalog::Usable>,
) -> Result<(RouteDecision, RouteInput<'a>), NoRoute> {
    if let Some(usable) = preferred.filter(|_| matches!(input.pin, Pin::Auto)) {
        let preferred = RouteInput { usable, ..input };
        let mut trial = state.clone();
        match routing::decide(&mut trial, &preferred) {
            Ok(decision) => {
                *state = trial;
                return Ok((decision, preferred));
            }
            Err(NoRoute::NothingUsable { .. }) => {}
            Err(other) => return Err(other),
        }
    }
    Ok((routing::decide(state, &input)?, input))
}

#[cfg(test)]
mod learned_task_tests {
    use super::*;
    use jev_judgment::domain::orchestration::Orchestration;
    use jev_judgment::domain::security::Security;

    fn signals(source: SignalSource) -> Signals {
        Signals {
            source,
            task: TaskType::Explain,
            task_confidence: 0.75,
            very_hard_p: 0.0,
            security_p: 0.0,
            edit_p: 0.1,
            continues_p: 0.3,
            correction_p: None,
            orchestration: Orchestration::default(),
            security_keywords: Security::None,
        }
    }

    #[test]
    fn a_local_rules_guess_is_filed_as_unclear_but_jev_and_the_security_rule_keep_their_label() {
        assert_eq!(learned_task(TaskType::Explain, Some(&signals(SignalSource::LocalRules))), TaskType::Unclear);
        assert_eq!(learned_task(TaskType::Security, Some(&signals(SignalSource::LocalRules))), TaskType::Security);
        assert_eq!(learned_task(TaskType::Explain, Some(&signals(SignalSource::Jev))), TaskType::Explain);
        assert_eq!(learned_task(TaskType::Feature, None), TaskType::Feature);
    }
}
