//! Choose the sample, count model calls, build and format the plan.

use std::collections::BTreeMap;

use serde_json::Value;

use super::data::Item;
use super::helpers::provider_of;
use super::pyjson::J;
use super::pynum::field;
use super::pyrandom::Random;

/// Model calls the plan will make.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Calls {
    pub answers: i64,
    pub grading: i64,
    pub cross_grading: i64,
    pub total: i64,
}

#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub created: String,
    pub seed: i64,
    pub snapshot: String,
    pub providers: Vec<String>,
    pub grader: String,
    pub cross_grader: Option<String>,
    pub cross_n: i64,
    pub calls: Calls,
    pub items: Vec<Item>,
}

impl Plan {
    pub fn to_j(&self) -> J {
        J::obj(vec![
            ("created", J::str(&self.created)),
            ("seed", J::Int(self.seed)),
            ("snapshot", J::str(&self.snapshot)),
            ("providers", J::strs(&self.providers)),
            ("grader", J::str(&self.grader)),
            ("cross_grader", J::opt_str(&self.cross_grader)),
            ("cross_n", J::Int(self.cross_n)),
            (
                "calls",
                J::obj(vec![
                    ("answers", J::Int(self.calls.answers)),
                    ("grading", J::Int(self.calls.grading)),
                    ("cross_grading", J::Int(self.calls.cross_grading)),
                    ("total", J::Int(self.calls.total)),
                ]),
            ),
            ("items", J::Arr(self.items.iter().map(Item::to_j).collect())),
        ])
    }

    /// A plan as stored in `plan.json`.
    pub fn from_value(v: &Value) -> Plan {
        let int = |parent: &Value, key: &str| parent.get(key).and_then(Value::as_i64).unwrap_or(0);
        let calls = v.get("calls").cloned().unwrap_or(Value::Null);
        Plan {
            created: field(v, "created"),
            seed: int(v, "seed"),
            snapshot: field(v, "snapshot"),
            providers: v.get("providers").and_then(Value::as_array).map(|a| a.iter().map(super::pynum::py_str).collect()).unwrap_or_default(),
            grader: field(v, "grader"),
            cross_grader: v.get("cross_grader").and_then(Value::as_str).map(str::to_string),
            cross_n: int(v, "cross_n"),
            calls: Calls {
                answers: int(&calls, "answers"),
                grading: int(&calls, "grading"),
                cross_grading: int(&calls, "cross_grading"),
                total: int(&calls, "total"),
            },
            items: v.get("items").and_then(Value::as_array).map(|a| a.iter().map(Item::from_value).collect()).unwrap_or_default(),
        }
    }
}

/// All known Sonnet misses, plus `per_type` other prompts per task type (seeded).
pub fn select_sample(items: &[Item], per_type: usize, types: Option<&[String]>, seed: i64) -> Vec<Item> {
    let mut sorted: Vec<&Item> = items.iter().collect();
    sorted.sort_by(|a, b| a.id.cmp(&b.id));
    let mut by_type: BTreeMap<&str, Vec<&Item>> = BTreeMap::new();
    for item in sorted {
        if types.is_none_or(|wanted| wanted.contains(&item.task_type)) {
            by_type.entry(&item.task_type).or_default().push(item);
        }
    }
    let mut chosen = Vec::new();
    for (task_type, group) in &by_type {
        let rest: Vec<&Item> = group.iter().copied().filter(|i| !i.miss).collect();
        let picked = Random::from_str(&format!("{seed}:{task_type}")).sample(&rest, per_type.min(rest.len()));
        for item in group.iter().filter(|i| i.miss) {
            chosen.push(Item { stratum: Some("miss".into()), ..(*item).clone() });
        }
        for item in picked {
            chosen.push(Item { stratum: Some("sample".into()), ..item.clone() });
        }
    }
    chosen
}

/// Model calls: one answer per (prompt, provider); one grader call per prompt (it grades every
/// answer to that prompt), plus the cross-grade sample.
pub fn count_calls(n_prompts: i64, n_providers: i64, cross_n: i64) -> Calls {
    let (answers, grading, cross) = (n_prompts * n_providers, n_prompts, cross_n.min(n_prompts));
    Calls { answers, grading, cross_grading: cross, total: answers + grading + cross }
}

pub struct PlanRequest<'a> {
    pub providers: &'a [String],
    pub per_type: usize,
    pub types: Option<&'a [String]>,
    pub seed: i64,
    pub snapshot: &'a str,
    pub grader: &'a str,
    pub cross_grader: Option<&'a str>,
    pub cross_n: i64,
    pub created: String,
}

pub fn build_plan(items: &[Item], req: &PlanRequest) -> Plan {
    let selected = select_sample(items, req.per_type, req.types, req.seed);
    let cross_n = if req.cross_grader.is_some() { req.cross_n } else { 0 };
    Plan {
        created: req.created.clone(),
        seed: req.seed,
        snapshot: req.snapshot.to_string(),
        providers: req.providers.to_vec(),
        grader: req.grader.to_string(),
        cross_grader: req.cross_grader.map(str::to_string),
        cross_n,
        calls: count_calls(selected.len() as i64, req.providers.len() as i64, cross_n),
        items: selected,
    }
}

pub fn format_plan(plan: &Plan) -> String {
    let mut per_type: BTreeMap<&str, (i64, i64)> = BTreeMap::new();
    for item in &plan.items {
        let counts = per_type.entry(&item.task_type).or_default();
        match item.stratum.as_deref() {
            Some("miss") => counts.0 += 1,
            Some("sample") => counts.1 += 1,
            _ => {}
        }
    }
    let grader = match &plan.cross_grader {
        Some(cross) if !cross.is_empty() => format!("grader: {}  cross-grader: {cross} (n={})", plan.grader, plan.cross_n),
        _ => format!("grader: {}  (no cross-grader)", plan.grader),
    };
    let mut lines = vec![
        format!("providers: {}", plan.providers.join(", ")),
        grader,
        format!("snapshot: {}", plan.snapshot),
        String::new(),
        format!("{:<14}{:>8}{:>8}{:>8}", "task type", "prompts", "misses", "sampled"),
    ];
    for (task_type, (miss, sample)) in &per_type {
        lines.push(format!("{task_type:<14}{:>8}{miss:>8}{sample:>8}", miss + sample));
    }
    let c = &plan.calls;
    lines.push(String::new());
    lines.push(format!("model calls: {} answers + {} grading + {} cross-grading = {} total", c.answers, c.grading, c.cross_grading, c.total));
    lines.push("(calls, not dollars: every call is a full agentic turn in the repo snapshot, so a".to_string());
    lines.push(" prompt costs roughly a Sonnet 'claude -p' run; grader calls read several answers)".to_string());
    if provider_of(&plan.grader) == "claude" && plan.cross_grader.as_deref().is_none_or(str::is_empty) {
        lines.push("note: the grader and the Sonnet baseline are both Claude; add --cross-grader to expose self-preference".to_string());
    }
    lines.join("\n")
}
