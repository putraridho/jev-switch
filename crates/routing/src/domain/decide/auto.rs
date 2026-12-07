//! Automatic routing: the chain's best pick, steered off a nearly spent Claude plan or a
//! provider whose backend served the wrong model last turn, and led by Antigravity on the
//! work it reads best (a video, a long context; see [`super::strengths`]).

use super::pinned::can_serve;
use super::stickiness::{stay, sticky};
use super::strengths::{Strength, antigravity_first, strength};
use super::task::TaskSource;
use super::{Choice, NoRoute, RouteInput, RoutingState};
use jev_catalog::domain::model_table::{ModelSpec, TaskType, pick};
use crate::domain::track_record::order_by_evidence;
use jev_shared::ProviderId;

/// Claude plan utilisation from which work is steered to other providers, leaving
/// the last of the quota for when Claude is the only option.
const PLAN_STEER_AT: f64 = 0.90;

pub(super) fn auto_choice(
    state: &mut RoutingState,
    input: &RouteInput,
    task: TaskType,
    source: TaskSource,
    chain: &[&'static ModelSpec],
) -> Result<Choice, NoRoute> {
    let current = state.current_spec().filter(|c| can_serve(c, task, input));
    let steer = steered(chain, task, input, state.steered_off);
    let steering_current = steer.excluded.iter().any(|p| current.is_some_and(|c| c.provider == *p));
    if let (TaskSource::NoSignals, Some(cur), false) = (source, current, steering_current) {
        return Ok(stay(cur, "Jev unavailable, keeping the current model".into(), false));
    }
    let chain = steer.chain.as_deref().unwrap_or(chain);
    let static_best = pick(chain, task, input.usable, input.allow, input.context_tokens).ok_or(NoRoute::NothingUsable { task })?;
    let learned = input.records.filter(|_| input.overrides.get(task).is_none()).map(|r| order_by_evidence(chain, task, r));
    let chain = learned.as_deref().unwrap_or(chain);
    let favoured = strength(task, input.context_tokens, input.video).filter(|_| input.overrides.get(task).is_none());
    let led = favoured.and_then(|_| antigravity_first(chain));
    let chain = led.as_deref().unwrap_or(chain);
    let best = pick(chain, task, input.usable, input.allow, input.context_tokens).ok_or(NoRoute::NothingUsable { task })?;
    let strength_note = favoured.filter(|_| best.spec.provider == ProviderId::Gemini).map(Strength::note);
    let evidence_note = (best.spec != static_best.spec && strength_note.is_none()).then(|| "preferred on accepted work so far".to_string());
    let mut choice = if steering_current {
        state.held = 0;
        let who = steer.excluded.iter().map(|p| p.as_str()).collect::<Vec<_>>().join(", ");
        stay(best.spec, format!("leaving {who} for an eligible alternative"), best.dropped_tier)
    } else if favoured == Some(Strength::Video) && strength_note.is_some() {
        state.held = 0;
        stay(best.spec, "best placed for this turn".into(), best.dropped_tier)
    } else {
        sticky(state, input, task, source, chain, best, current)
    };
    if let Some(note) = steer.note.filter(|_| !steer.excluded.contains(&choice.spec.provider)) {
        choice.why = format!("{}; {note}", choice.why);
    }
    if let Some(note) = strength_note.filter(|_| choice.spec == best.spec) {
        choice.why = format!("{}; {note}", choice.why);
    }
    if let Some(note) = evidence_note.filter(|_| choice.spec == best.spec) {
        choice.why = format!("{}; {note}", choice.why);
    }
    Ok(choice)
}

/// The chain minus the providers the session is steering away from, and why. Two reasons
/// steer: Claude's plan nearly used up, and a provider whose backend just served a different
/// model than asked. If nothing else can serve, `chain` is `None` and the steering is dropped,
/// so it never leaves the user without an answer.
struct Steer {
    chain: Option<Vec<&'static ModelSpec>>,
    excluded: Vec<ProviderId>,
    note: Option<String>,
}

fn steered(chain: &[&'static ModelSpec], task: TaskType, input: &RouteInput, steered_off: Option<ProviderId>) -> Steer {
    let mut excluded: Vec<ProviderId> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    if let Some(used) = (input.plan_utilization)(ProviderId::Claude).filter(|u| *u >= PLAN_STEER_AT) {
        excluded.push(ProviderId::Claude);
        notes.push(format!("steered off claude (plan {:.0}% used)", used * 100.0));
    }
    if let Some(p) = steered_off {
        excluded.push(p);
        notes.push(format!("steered off {p} (served the wrong model last turn)"));
    }
    if excluded.is_empty() {
        return Steer { chain: None, excluded: vec![], note: None };
    }
    let others: Vec<_> = chain.iter().copied().filter(|s| !excluded.contains(&s.provider)).collect();
    if pick(&others, task, input.usable, input.allow, input.context_tokens).is_none() {
        return Steer { chain: None, excluded: vec![], note: None };
    }
    Steer { chain: Some(others), excluded, note: Some(notes.join("; ")) }
}
