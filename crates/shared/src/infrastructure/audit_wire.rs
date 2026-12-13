//! JSON representation of the shared audit entries.

use std::borrow::Cow;

use serde::{de, Deserialize, Deserializer, Serialize};

use crate::domain::acceptance::{Acceptance, Quality, Rejection, Rework};
use crate::domain::audit::{Entry, Event, Outcome, Surface, Verdict};
use crate::Measurement;
use super::token_usage_wire::MeasurementWire;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum OutcomeWire {
    Answered,
    NoRoute,
    Failed,
    Cancelled,
}

impl From<Outcome> for OutcomeWire {
    fn from(value: Outcome) -> Self {
        match value {
            Outcome::Answered => Self::Answered,
            Outcome::NoRoute => Self::NoRoute,
            Outcome::Failed => Self::Failed,
            Outcome::Cancelled => Self::Cancelled,
        }
    }
}

impl From<OutcomeWire> for Outcome {
    fn from(value: OutcomeWire) -> Self {
        match value {
            OutcomeWire::Answered => Self::Answered,
            OutcomeWire::NoRoute => Self::NoRoute,
            OutcomeWire::Failed => Self::Failed,
            OutcomeWire::Cancelled => Self::Cancelled,
        }
    }
}

#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum SurfaceWire {
    #[default]
    Tui,
    Acp,
}

impl SurfaceWire {
    /// The terminal agent's lines stay as they were: only another front end is written.
    fn is_tui(&self) -> bool {
        *self == Self::Tui
    }
}

impl From<Surface> for SurfaceWire {
    fn from(value: Surface) -> Self {
        match value {
            Surface::Tui => Self::Tui,
            Surface::Acp => Self::Acp,
        }
    }
}

impl From<SurfaceWire> for Surface {
    fn from(value: SurfaceWire) -> Self {
        match value {
            SurfaceWire::Tui => Self::Tui,
            SurfaceWire::Acp => Self::Acp,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum VerdictWire {
    Passed,
    Failed,
}

impl From<Verdict> for VerdictWire {
    fn from(value: Verdict) -> Self {
        match value {
            Verdict::Passed => Self::Passed,
            Verdict::Failed => Self::Failed,
        }
    }
}

impl From<VerdictWire> for Verdict {
    fn from(value: VerdictWire) -> Self {
        match value {
            VerdictWire::Passed => Self::Passed,
            VerdictWire::Failed => Self::Failed,
        }
    }
}

#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum AcceptanceWire {
    Accepted,
    RejectedCheckFailed,
    RejectedReverted,
    RejectedCorrected,
    #[default]
    Unverified,
}

impl From<Acceptance> for AcceptanceWire {
    fn from(value: Acceptance) -> Self {
        match value {
            Acceptance::Accepted => Self::Accepted,
            Acceptance::Rejected(Rejection::VerificationFailed) => Self::RejectedCheckFailed,
            Acceptance::Rejected(Rejection::Reverted) => Self::RejectedReverted,
            Acceptance::Rejected(Rejection::Corrected) => Self::RejectedCorrected,
            Acceptance::Unverified => Self::Unverified,
        }
    }
}

impl From<AcceptanceWire> for Acceptance {
    fn from(value: AcceptanceWire) -> Self {
        match value {
            AcceptanceWire::Accepted => Self::Accepted,
            AcceptanceWire::RejectedCheckFailed => Self::Rejected(Rejection::VerificationFailed),
            AcceptanceWire::RejectedReverted => Self::Rejected(Rejection::Reverted),
            AcceptanceWire::RejectedCorrected => Self::Rejected(Rejection::Corrected),
            AcceptanceWire::Unverified => Self::Unverified,
        }
    }
}

#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum ReworkWire {
    #[default]
    None,
    AfterFailedCheck,
    AfterRevert,
    AfterCorrection,
}

impl From<Rework> for ReworkWire {
    fn from(value: Rework) -> Self {
        match value {
            Rework::None => Self::None,
            Rework::AfterFailedCheck => Self::AfterFailedCheck,
            Rework::AfterRevert => Self::AfterRevert,
            Rework::AfterCorrection => Self::AfterCorrection,
        }
    }
}

impl From<ReworkWire> for Rework {
    fn from(value: ReworkWire) -> Self {
        match value {
            ReworkWire::None => Self::None,
            ReworkWire::AfterFailedCheck => Self::AfterFailedCheck,
            ReworkWire::AfterRevert => Self::AfterRevert,
            ReworkWire::AfterCorrection => Self::AfterCorrection,
        }
    }
}

/// The quality fields of a turn line; every one reads as its empty value when missing.
#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Eq)]
struct QualityWire {
    #[serde(default)]
    task: String,
    #[serde(default)]
    acceptance: AcceptanceWire,
    #[serde(default)]
    verify_ms: u64,
    #[serde(default)]
    retries: u32,
    #[serde(default)]
    rework: ReworkWire,
    #[serde(default)]
    spent_tokens: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    rejected_attempts: Vec<RejectedAttemptWire>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
struct RejectedAttemptWire {
    model: String,
    task: String,
    spent_tokens: u64,
}

impl QualityWire {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

impl From<Quality> for QualityWire {
    fn from(q: Quality) -> Self {
        Self { task: q.task, acceptance: q.acceptance.into(), verify_ms: q.verify_ms, retries: q.retries, rework: q.rework.into(), spent_tokens: q.spent_tokens,
            rejected_attempts: q.rejected_attempts.into_iter().map(|a| RejectedAttemptWire { model: a.model, task: a.task, spent_tokens: a.spent_tokens }).collect() }
    }
}

impl From<QualityWire> for Quality {
    fn from(q: QualityWire) -> Self {
        Self { task: q.task, acceptance: q.acceptance.into(), verify_ms: q.verify_ms, retries: q.retries, rework: q.rework.into(), spent_tokens: q.spent_tokens,
            rejected_attempts: q.rejected_attempts.into_iter().map(|a| crate::domain::acceptance::RejectedAttempt { model: a.model, task: a.task, spent_tokens: a.spent_tokens }).collect() }
    }
}

/// Written as an internally tagged enum flattened into [`EntryWire`]; read through the flat
/// [`LineWire`] instead (see there).
#[derive(Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
enum EventWire {
    Turn {
        model: String,
        outcome: OutcomeWire,
        elapsed_ms: u64,
        in_tokens: Option<u64>,
        out_tokens: Option<u64>,
        prompt: String,
        #[serde(default)]
        cached_tokens: Option<u64>,
        #[serde(default)]
        context_tokens: u64,
        #[serde(default)]
        tool_calls: u32,
        #[serde(default, skip_serializing_if = "MeasurementWire::is_reported")]
        measurement: MeasurementWire,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        verdict: Option<VerdictWire>,
        #[serde(default, skip_serializing_if = "QualityWire::is_empty")]
        quality: QualityWire,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<String>,
        #[serde(default, skip_serializing_if = "SurfaceWire::is_tui")]
        surface: SurfaceWire,
    },
    Export { path: String },
    Profile { name: String },
}

impl From<Event> for EventWire {
    fn from(value: Event) -> Self {
        match value {
            Event::Turn { model, outcome, measurement, elapsed_ms, in_tokens, out_tokens, prompt, cached_tokens, context_tokens, tool_calls, verdict, quality, why, surface } => {
                let reported = measurement == Measurement::Reported;
                Self::Turn {
                    model,
                    outcome: outcome.into(),
                    elapsed_ms,
                    in_tokens: reported.then_some(in_tokens),
                    out_tokens: reported.then_some(out_tokens),
                    prompt,
                    cached_tokens: reported.then_some(cached_tokens),
                    context_tokens,
                    tool_calls,
                    measurement: measurement.into(),
                    verdict: verdict.map(Into::into),
                    quality: quality.into(),
                    why,
                    surface: surface.into(),
                }
            }
            Event::Export { path } => Self::Export { path },
            Event::Profile { name } => Self::Profile { name },
        }
    }
}

impl From<EventWire> for Event {
    fn from(value: EventWire) -> Self {
        match value {
            EventWire::Turn { model, outcome, measurement, elapsed_ms, in_tokens, out_tokens, prompt, cached_tokens, context_tokens, tool_calls, verdict, quality, why, surface } =>
                Self::Turn { model, outcome: outcome.into(), measurement: measurement.into(), elapsed_ms, in_tokens: in_tokens.unwrap_or_default(), out_tokens: out_tokens.unwrap_or_default(), prompt, cached_tokens: cached_tokens.unwrap_or_default(), context_tokens, tool_calls, verdict: verdict.map(Into::into), quality: quality.into(), why, surface: surface.into() },
            EventWire::Export { path } => Self::Export { path },
            EventWire::Profile { name } => Self::Profile { name },
        }
    }
}

#[derive(Serialize)]
pub struct EntryWire {
    ts_ms: u64,
    project: String,
    #[serde(flatten)]
    event: EventWire,
}

impl From<&Entry> for EntryWire {
    fn from(value: &Entry) -> Self {
        Self { ts_ms: value.ts_ms, project: value.project.clone(), event: value.event.clone().into() }
    }
}

impl From<EntryWire> for Entry {
    fn from(value: EntryWire) -> Self {
        Self { ts_ms: value.ts_ms, project: value.project, event: value.event.into() }
    }
}

/// One line as it is read: every field of every event side by side, strings borrowed from
/// the line when they hold no escapes.
///
/// `#[serde(flatten)]` over an internally tagged enum makes serde buffer each line into an
/// intermediate tree and walk it twice; on a long audit log that was most of jev-code's
/// start-up. One flat pass reads the same lines into the same entries: a missing field a
/// variant needs, an unknown event or a value of the wrong type still rejects the line.
#[derive(Deserialize)]
struct LineWire<'a> {
    ts_ms: u64,
    #[serde(borrow)]
    project: Cow<'a, str>,
    #[serde(borrow)]
    event: Cow<'a, str>,
    #[serde(borrow, default)]
    model: Option<Cow<'a, str>>,
    #[serde(default)]
    outcome: Option<OutcomeWire>,
    #[serde(default)]
    elapsed_ms: Option<u64>,
    #[serde(default)]
    in_tokens: Option<u64>,
    #[serde(default)]
    out_tokens: Option<u64>,
    #[serde(borrow, default)]
    prompt: Option<Cow<'a, str>>,
    #[serde(default)]
    cached_tokens: Option<u64>,
    #[serde(default)]
    context_tokens: u64,
    #[serde(default)]
    tool_calls: u32,
    #[serde(default)]
    measurement: MeasurementWire,
    #[serde(default)]
    verdict: Option<VerdictWire>,
    #[serde(default)]
    quality: QualityWire,
    #[serde(borrow, default)]
    why: Option<Cow<'a, str>>,
    #[serde(default)]
    surface: SurfaceWire,
    #[serde(borrow, default)]
    path: Option<Cow<'a, str>>,
    #[serde(borrow, default)]
    name: Option<Cow<'a, str>>,
}

const EVENTS: &[&str] = &["turn", "export", "profile"];

impl<'a> LineWire<'a> {
    fn into_wire<E: de::Error>(self) -> Result<EntryWire, E> {
        fn need<T, E: de::Error>(v: Option<T>, field: &'static str) -> Result<T, E> {
            v.ok_or_else(|| E::missing_field(field))
        }
        let event = match &*self.event {
            "turn" => EventWire::Turn {
                model: need(self.model, "model")?.into_owned(),
                outcome: need(self.outcome, "outcome")?,
                elapsed_ms: need(self.elapsed_ms, "elapsed_ms")?,
                in_tokens: self.in_tokens,
                out_tokens: self.out_tokens,
                prompt: need(self.prompt, "prompt")?.into_owned(),
                cached_tokens: self.cached_tokens,
                context_tokens: self.context_tokens,
                tool_calls: self.tool_calls,
                measurement: self.measurement,
                verdict: self.verdict,
                quality: self.quality,
                why: self.why.map(Cow::into_owned),
                surface: self.surface,
            },
            "export" => EventWire::Export { path: need(self.path, "path")?.into_owned() },
            "profile" => EventWire::Profile { name: need(self.name, "name")?.into_owned() },
            other => return Err(E::unknown_variant(other, EVENTS)),
        };
        Ok(EntryWire { ts_ms: self.ts_ms, project: self.project.into_owned(), event })
    }
}

impl<'de> Deserialize<'de> for EntryWire {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        LineWire::deserialize(d)?.into_wire()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::acceptance::Quality;

    fn turn(quality: Quality) -> Entry {
        Entry {
            ts_ms: 1,
            project: "/p".into(),
            event: Event::Turn { model: "m".into(), outcome: Outcome::Answered, measurement: Measurement::Reported, elapsed_ms: 5, in_tokens: 1, out_tokens: 1, prompt: "x".into(), cached_tokens: 0, context_tokens: 0, tool_calls: 0, verdict: None, quality, why: None, surface: Surface::Tui },
        }
    }

    #[test]
    fn quality_survives_a_round_trip() {
        let q = Quality { task: "feature".into(), acceptance: Acceptance::Rejected(Rejection::Corrected), verify_ms: 1200, retries: 2, rework: Rework::AfterCorrection, spent_tokens: 4321,
            rejected_attempts: vec![crate::domain::acceptance::RejectedAttempt { model: "claude · sonnet".into(), task: "feature".into(), spent_tokens: 1000 }] };
        let line = serde_json::to_string(&EntryWire::from(&turn(q.clone()))).unwrap();
        let Event::Turn { quality, .. } = Entry::from(serde_json::from_str::<EntryWire>(&line).unwrap()).event else { panic!() };
        assert_eq!(quality, q);
    }

    #[test]
    fn a_line_without_quality_reads_as_unverified_and_an_empty_one_is_not_written() {
        let old = r#"{"ts_ms":1,"project":"/p","event":"turn","model":"m","outcome":"answered","elapsed_ms":5,"in_tokens":1,"out_tokens":1,"prompt":"x"}"#;
        let Event::Turn { quality, .. } = Entry::from(serde_json::from_str::<EntryWire>(old).unwrap()).event else { panic!() };
        assert_eq!(quality, Quality::default());
        assert_eq!(quality.acceptance, Acceptance::Unverified);
        let line = serde_json::to_string(&EntryWire::from(&turn(Quality::default()))).unwrap();
        assert!(!line.contains("quality"), "{line}");
        let partial = old.replace(r#""prompt":"x""#, r#""prompt":"x","quality":{"acceptance":"accepted"}"#);
        let Event::Turn { quality, .. } = Entry::from(serde_json::from_str::<EntryWire>(&partial).unwrap()).event else { panic!() };
        assert_eq!((quality.acceptance, quality.spent_tokens), (Acceptance::Accepted, 0));
    }

    #[test]
    fn a_line_without_a_surface_came_from_the_terminal_agent_and_the_editor_one_round_trips() {
        let old = r#"{"ts_ms":1,"project":"/p","event":"turn","model":"m","outcome":"answered","elapsed_ms":5,"in_tokens":1,"out_tokens":1,"prompt":"x"}"#;
        let Event::Turn { surface, .. } = Entry::from(serde_json::from_str::<EntryWire>(old).unwrap()).event else { panic!() };
        assert_eq!(surface, Surface::Tui);
        let Event::Turn { model, outcome, measurement, elapsed_ms, in_tokens, out_tokens, prompt, cached_tokens, context_tokens, tool_calls, verdict, quality, why, .. } = turn(Quality::default()).event else { panic!() };
        let acp = Entry { ts_ms: 1, project: "/p".into(), event: Event::Turn { model, outcome, measurement, elapsed_ms, in_tokens, out_tokens, prompt, cached_tokens, context_tokens, tool_calls, verdict, quality, why, surface: Surface::Acp } };
        let line = serde_json::to_string(&EntryWire::from(&acp)).unwrap();
        assert!(line.contains(r#""surface":"acp""#), "{line}");
        assert_eq!(Entry::from(serde_json::from_str::<EntryWire>(&line).unwrap()), acp);
    }
}
