use super::models::{allowed_for, models};
use super::{ModelSpec, Overrides, TaskType};
use crate::domain::evidence::{rank, tiers, Basis, Unmeasured};

/// Apply the two filters every chain must pass, whatever its source.
fn admit(
    specs: impl IntoIterator<Item = &'static ModelSpec>,
    task: TaskType,
    very_hard: bool,
) -> Vec<&'static ModelSpec> {
    specs.into_iter().filter(|s| (very_hard || !s.very_hard_only) && allowed_for(task, s)).collect()
}

/// Best-first models for `task`, ranked by measured evidence (see [`crate::domain::evidence`]):
/// every routed catalog model of the task's tiers, measured ones by score with ties settled by
/// cost, unmeasured ones after them by tier. `very_hard_only` models appear only if `very_hard`.
pub fn default_chain(task: TaskType, very_hard: bool) -> Vec<&'static ModelSpec> {
    let band = tiers(task);
    let pool = admit(models().iter().filter(|s| s.routed && band.contains(&s.tier)), task, very_hard);
    rank(&pool, Basis::Task(task), Unmeasured::ByTier)
}

/// Like [`default_chain`], but an override replaces the default list. The hard filters still
/// apply to overrides, so a config file cannot send Security to DeepSeek.
pub fn chain_with(task: TaskType, very_hard: bool, overrides: &Overrides) -> Vec<&'static ModelSpec> {
    match overrides.get(task) {
        Some(list) => admit(list.iter().copied(), task, very_hard),
        None => default_chain(task, very_hard),
    }
}
