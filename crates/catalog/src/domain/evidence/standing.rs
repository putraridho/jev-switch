//! Why the evidence put a model first, in the few words the route line has room for.

use super::families::family_of;
use super::figures::Figure;
use super::predictors::Basis;
use super::rank::{by_cost, ranked, Unmeasured};
use crate::domain::model_table::ModelSpec;

/// What settled a statistical tie in the chosen model's favour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cheaper {
    PerTask,
    PerToken,
}

/// How the chosen model stands among the models that could serve the turn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Standing {
    /// The best measured, outside the tie band of any other.
    Best(&'static Figure),
    /// Tied on measured score with another model, and first among the tie because of `cheaper`
    /// (`None` when nothing told them apart and the order decided).
    Tied { lead: &'static Figure, cheaper: Option<Cheaper> },
    /// No figure measures it for this work, nor any model that could serve.
    Unmeasured,
}

impl Standing {
    /// One route-line clause, with no `;` in it.
    pub fn note(&self, basis: Basis) -> String {
        let work = basis.label();
        match self {
            Self::Best(lead) => format!("best measured for {work}: {}", lead.shown()),
            Self::Tied { lead, cheaper: Some(Cheaper::PerTask) } => {
                format!("tied on measured score for {work}, cheaper per task: {}", lead.shown())
            }
            Self::Tied { lead, cheaper: Some(Cheaper::PerToken) } => {
                format!("tied on measured score for {work}, cheaper per token: {}", lead.shown())
            }
            Self::Tied { lead, cheaper: None } => format!("tied on measured score for {work}: {}", lead.shown()),
            Self::Unmeasured => match basis {
                Basis::Task(_) => format!("no measured evidence for {work}, ranked by tier"),
                Basis::Situation(_) => format!("no measured evidence for {work}"),
            },
        }
    }
}

/// How `chosen` stands for `basis` among `servable` (the models that could take the turn, in
/// the order they were offered). `None` when `chosen` is not the evidence's first choice
/// among them, so the evidence did not pick it.
pub fn standing(chosen: &ModelSpec, servable: &[&'static ModelSpec], basis: Basis) -> Option<Standing> {
    let entries = ranked(servable, basis, Unmeasured::AsGiven);
    let first = entries.first()?;
    if first.spec != chosen {
        return None;
    }
    let Some(measured) = first.measured else { return Some(Standing::Unmeasured) };
    let mine = family_of(chosen.id).map(|f| f.0);
    let rivals: Vec<_> = entries[1..]
        .iter()
        .filter(|e| e.group == first.group && family_of(e.spec.id).map(|f| f.0.name) != mine.map(|f| f.name))
        .collect();
    if rivals.is_empty() {
        return Some(Standing::Best(measured.lead));
    }
    let per_task = |f: Option<&super::families::Family>| f.and_then(|f| f.cost_per_task.as_ref()).map(|c| c.usd);
    let cheaper = if rivals.iter().all(|r| strictly_less(per_task(mine), per_task(family_of(r.spec.id).map(|f| f.0)))) {
        Some(Cheaper::PerTask)
    } else if rivals.iter().all(|r| by_cost(mine, family_of(r.spec.id).map(|f| f.0)).is_lt()) {
        Some(Cheaper::PerToken)
    } else {
        None
    };
    Some(Standing::Tied { lead: measured.lead, cheaper })
}

fn strictly_less(a: Option<f64>, b: Option<f64>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a < b,
        (Some(_), None) => true,
        _ => false,
    }
}
