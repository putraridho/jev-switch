//! A whole delegation: judge the brief, then run workers until one succeeds.

use std::collections::HashSet;

use serde_json::Value;

use jev_backend::ProviderId;
use jev_judgment::domain::want::ProviderWant;
use crate::application::delegator::outcome::{AttemptOutcome, Finished};
use crate::domain::brief_signals::BriefSignals;
use crate::domain::delegation::{DelegateRequest, DelegateResult};
use crate::domain::worker_part::{Part, TakeOver};
use crate::domain::worker_prompt::worker_prompt;

use super::{lock, Delegator};

/// A worker that fails in a way another provider can fix is retried this many times in
/// all (so: once more), on the next worker pick.
pub const MAX_WORKER_ATTEMPTS: u32 = 2;

/// Jev's judgment of a brief, as the signals a worker pick reads.
fn signals_of(w: &ProviderWant, read_only: bool) -> BriefSignals {
    BriefSignals { task: w.task, security_p: w.security_p, edit_p: w.edit_p, read_only }
}

impl Delegator {
    /// Judge the brief, then run workers until one succeeds or the attempts are used up.
    /// Nothing reaches the main tree here: that is [`Delegator::settle`]'s.
    pub(super) async fn run(&self, req: DelegateRequest) -> Finished {
        // The brief is a prompt like any other: the privacy policy decides which providers may
        // have it, and Jev (a cloud service) is asked only when some cloud provider may.
        let repo = self.worktrees.repo();
        let outgoing = worker_prompt(&req.brief, &req.files, req.read_only);
        let screen = self.policy.screen(&repo, &outgoing, &req.brief);
        let mut excluded: HashSet<(ProviderId, String)> = HashSet::new();
        for p in jev_shared::ALL_PROVIDERS.into_iter().filter(|p| !screen.permitted.contains(p)) {
            excluded.extend(jev_catalog::domain::model_table::models().iter().filter(|m| m.provider == p).map(|m| (m.provider, m.id.to_string())));
        }
        if screen.permitted.is_empty() {
            return Finished::done(DelegateResult::failed(format!("not delegated: {}", screen.refusal), Vec::new()));
        }
        let want = match screen.judge_prompt {
            Some(prompt) => (self.judge)(prompt).await,
            None => None,
        };
        let signals = want.as_ref().map_or_else(BriefSignals::unjudged, |w| signals_of(w, req.read_only));
        let jev = want.map_or(Value::Null, |w| w.signals.to_json());
        let mut retries: Vec<String> = Vec::new();
        let mut part = Part::first(req.part.as_deref(), &req.brief);
        for attempt in 1..=MAX_WORKER_ATTEMPTS {
            match self.attempt(&req, &signals, &jev, &excluded, attempt, &part).await {
                Ok(finished) => {
                    if let Some(p) = finished.answered_by() {
                        lock(&self.runtime).note_success(p, (self.now)());
                    }
                    return finished.with_retries(retries, part.took_over.clone());
                }
                Err(AttemptOutcome::Stop(message)) => return Finished::done(DelegateResult::failed(message, retries)),
                Err(AttemptOutcome::Refused { spec, why }) => {
                    excluded.insert((spec.provider, spec.id.to_string()));
                    // Nothing ran: the next try is still this part's first worker.
                    retries.push(format!("{} {} was not started: {why}", spec.provider, spec.id));
                    if attempt == MAX_WORKER_ATTEMPTS {
                        return Finished::done(DelegateResult::failed(format!("not delegated: {why}"), retries));
                    }
                }
                Err(AttemptOutcome::Failed(f)) => {
                    let react = lock(&self.runtime).react(f.spec.provider, f.spec.id, &f.err, &mut excluded, (self.now)());
                    match react {
                        Some(note) if attempt < MAX_WORKER_ATTEMPTS => {
                            retries.push(note);
                            let limit = matches!(f.err.kind, jev_backend::ErrorKind::Quota { .. });
                            part = part.retry(TakeOver { worker_id: f.id.clone(), provider: f.spec.provider.to_string(), limit });
                        }
                        _ => {
                            let mut failed = DelegateResult::failed(format!("{} {} failed: {}", f.spec.provider, f.spec.id, f.err.message), retries);
                            failed.worker_id = f.id;
                            failed.provider = Some(f.spec.provider);
                            failed.model = Some(f.spec.id.to_string());
                            return Finished::done(failed);
                        }
                    }
                }
            }
        }
        Finished::done(DelegateResult::failed("no worker succeeded".into(), retries))
    }
}
