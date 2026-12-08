//! The ranking rule: measured models first, by their weighted score, with statistical ties
//! settled by cost; unmeasured models after them.

use std::cmp::{Ordering, Reverse};

use super::benchmark::Benchmark;
use super::families::{family_of, Family, FAMILIES};
use super::figures::{Figure, FIGURES};
use super::predictors::{predictors, Basis};
use super::source::Origin;
use crate::domain::model_table::ModelSpec;

/// The share of its value a vendor-reported figure keeps. Vendors' own numbers sit at the top
/// of the independent range: Anthropic reports 66.4% for Opus 5.5 on Terminal-Bench 4.0, where
/// Vals AI measured 65.15% and Artificial Analysis 59.6%.
pub const VENDOR_DISCOUNT: f64 = 0.95;

/// The figure that counts for a measured model on a benchmark: an independent one when there
/// is one, else a vendor's; the newest first; the table's order when two share a day.
pub fn counted(family: &str, benchmark: Benchmark) -> Option<&'static Figure> {
    FIGURES
        .iter()
        .filter(|f| f.family == family && f.benchmark == benchmark)
        .min_by_key(|f| (f.source.origin != Origin::Independent, Reverse(f.source.date)))
}

/// The best counted figure on a benchmark across the table: what scores 100.
fn best(benchmark: Benchmark) -> Option<f64> {
    FAMILIES
        .iter()
        .filter_map(|f| counted(f.name, benchmark))
        .map(|f| f.value)
        .reduce(|a, b| if benchmark.better(b, a) { b } else { a })
}

/// How a model scores on one kind of work.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measured {
    /// 0 to 100: the weighted mean of its normalized figures, a benchmark it has no figure for
    /// counting as 0, so missing evidence never helps.
    pub score: f64,
    /// The figure of the heaviest benchmark it has, to show on the route line.
    pub lead: &'static Figure,
}

/// `spec`'s score for `basis`, or `None` when no figure measures it for that work.
pub fn measured(spec: &ModelSpec, basis: Basis) -> Option<Measured> {
    let (family, _) = family_of(spec.id)?;
    let weights = predictors(basis).weights;
    let total: f64 = weights.iter().map(|(_, w)| w).sum();
    let mut sum = 0.0;
    let mut lead: Option<(&'static Figure, f64)> = None;
    for (benchmark, weight) in weights {
        let Some(figure) = counted(family.name, *benchmark) else { continue };
        let top = best(*benchmark).unwrap_or(figure.value);
        let kept = if figure.source.origin == Origin::Vendor { VENDOR_DISCOUNT } else { 1.0 };
        sum += weight * benchmark.normalized(figure.value, top) * kept;
        if lead.is_none_or(|(_, w)| *weight > w) {
            lead = Some((figure, *weight));
        }
    }
    lead.map(|(lead, _)| Measured { score: if total > 0.0 { sum / total } else { 0.0 }, lead })
}

/// Where unmeasured models go, after every measured one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unmeasured {
    /// Higher tier first, then the given order (a task's default chain).
    ByTier,
    /// The given order (re-ranking a chain that is already ordered).
    AsGiven,
}

/// One model's place in a ranking.
pub(super) struct Entry {
    pub spec: &'static ModelSpec,
    pub measured: Option<Measured>,
    /// Measured models of the same group are a statistical tie.
    pub group: usize,
}

/// `models` ranked for `basis`. Measured models come first, by score; a run of models within
/// the tie band of the run's best is ordered by cost per task, then blended price per token,
/// then the measured model's own id order, then the given order. Unmeasured models follow,
/// never above a measured one.
pub fn rank(models: &[&'static ModelSpec], basis: Basis, unmeasured: Unmeasured) -> Vec<&'static ModelSpec> {
    ranked(models, basis, unmeasured).into_iter().map(|e| e.spec).collect()
}

pub(super) fn ranked(models: &[&'static ModelSpec], basis: Basis, unmeasured: Unmeasured) -> Vec<Entry> {
    let band = predictors(basis).tie_band;
    let (mut known, mut unknown): (Vec<_>, Vec<_>) = models
        .iter()
        .copied()
        .enumerate()
        .map(|(at, spec)| (at, spec, measured(spec, basis)))
        .partition(|(_, _, m)| m.is_some());
    let score = |m: &Option<Measured>| m.map_or(0.0, |m| m.score);
    known.sort_by(|a, b| score(&b.2).total_cmp(&score(&a.2)).then(a.0.cmp(&b.0)));
    let mut out = Vec::with_capacity(models.len());
    let mut start = 0;
    while start < known.len() {
        let floor = score(&known[start].2) - band;
        let end = start + known[start..].iter().take_while(|k| score(&k.2) >= floor).count();
        let mut tie = known[start..end].to_vec();
        tie.sort_by(|a, b| cheaper(a.1, b.1).then(a.0.cmp(&b.0)));
        out.extend(tie.into_iter().map(|(_, spec, measured)| Entry { spec, measured, group: start }));
        start = end;
    }
    match unmeasured {
        Unmeasured::ByTier => unknown.sort_by_key(|(at, spec, _)| (Reverse(spec.tier), *at)),
        Unmeasured::AsGiven => unknown.sort_by_key(|(at, _, _)| *at),
    }
    out.extend(unknown.into_iter().map(|(_, spec, _)| Entry { spec, measured: None, group: usize::MAX }));
    out
}

/// Cost per task, then blended price, then place among the measured model's ids; an unknown
/// cost or price sorts after a known one.
pub(super) fn cheaper(a: &ModelSpec, b: &ModelSpec) -> Ordering {
    let (fa, fb) = (family_of(a.id), family_of(b.id));
    by_cost(fa.map(|f| f.0), fb.map(|f| f.0)).then(fa.map(|f| f.1).cmp(&fb.map(|f| f.1)))
}

/// Cost per task, then blended price.
pub(super) fn by_cost(a: Option<&Family>, b: Option<&Family>) -> Ordering {
    let task = |f: Option<&Family>| f.and_then(|f| f.cost_per_task.as_ref()).map(|c| c.usd);
    let token = |f: Option<&Family>| f.and_then(|f| f.price.as_ref()).map(|p| p.blended());
    known_first(task(a), task(b)).then(known_first(token(a), token(b)))
}

fn known_first(a: Option<f64>, b: Option<f64>) -> Ordering {
    match (a, b) {
        (Some(a), Some(b)) => a.total_cmp(&b),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}
