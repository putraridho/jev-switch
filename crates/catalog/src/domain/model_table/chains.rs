use super::models::{allowed_for, models};
use super::{ModelSpec, Overrides, TaskType};
use crate::domain::evidence::{rank, tiers, Basis, Unmeasured};
use jev_shared::{ProviderId, Verification};

/// Apply the two filters every chain must pass, whatever its source.
fn admit(
    specs: impl IntoIterator<Item = &'static ModelSpec>,
    task: TaskType,
    very_hard: bool,
) -> Vec<&'static ModelSpec> {
    specs.into_iter().filter(|s| (very_hard || !s.very_hard_only) && allowed_for(task, s)).collect()
}

/// Best-first models for `task` among the providers `auto_routes` admits, ranked by measured
/// evidence (see [`crate::domain::evidence`]): every routed catalog model of the task's tiers,
/// measured ones by score with ties settled by cost, unmeasured ones after them by tier.
/// `very_hard_only` models appear only if `very_hard`.
fn ranked_chain(task: TaskType, very_hard: bool, auto_routes: impl Fn(ProviderId) -> bool) -> Vec<&'static ModelSpec> {
    let band = tiers(task);
    let pool = admit(models().iter().filter(|s| s.routed && auto_routes(s.provider) && band.contains(&s.tier)), task, very_hard);
    rank(&pool, Basis::Task(task), Unmeasured::ByTier)
}

/// The default chain for `task`: verified providers only. Beta providers are never picked
/// automatically unless the user opts them in (`JEV_BETA_PROVIDERS`, see [`chain_with`]); a pin
/// or a `JEV_CHAINS` list reaches them too.
pub fn default_chain(task: TaskType, very_hard: bool) -> Vec<&'static ModelSpec> {
    ranked_chain(task, very_hard, |p| p.verification() == Verification::Verified)
}

/// The chain routing uses: the user's `JEV_CHAINS` list for `task` if there is one, otherwise
/// the ranked chain over verified providers plus any opted-in beta ones. The hard filters still
/// apply to overrides, so a config file cannot send Security to DeepSeek.
pub fn chain_with(task: TaskType, very_hard: bool, overrides: &Overrides) -> Vec<&'static ModelSpec> {
    match overrides.get(task) {
        Some(list) => admit(list.iter().copied(), task, very_hard),
        None => ranked_chain(task, very_hard, |p| overrides.auto_routes(p)),
    }
}
