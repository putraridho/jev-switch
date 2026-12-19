//! Plan utilization and the DeepSeek balance: what each provider reports about how much
//! of its allowance is used.

use kael_backend::{PlanUsage, ProviderId};

use crate::domain::credit::{Credit, CreditReading};

use super::Runtime;

/// Whether a model slug names a Jitera AI Controller route (`jitera`, `jitera-small`, ...).
fn is_jitera_model_id(id: &str) -> bool {
    let lower = id.trim().to_ascii_lowercase();
    lower == "jitera" || lower.starts_with("jitera-")
}

/// The least time between two background quota questions for a provider.
const PLAN_FETCH_EVERY_MS: u64 = 5 * 60 * 1000;

/// What a background quota fetch has found, and when it was last started.
#[derive(Debug, Default)]
pub(super) struct PlanSlot {
    pub(super) reading: std::sync::Arc<std::sync::Mutex<Option<PlanUsage>>>,
    asked_ms: Option<u64>,
}

impl PlanSlot {
    fn reading(&self) -> Option<PlanUsage> {
        self.reading.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }
}

/// Order balance observations by request start, so a slow older response cannot overwrite
/// a newer empty balance or release a hold raised after that request began.
fn store_credit(slot: &std::sync::Mutex<Option<CreditReading>>, credit: Credit, at_ms: u64) {
    let mut reading = slot.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if reading.as_ref().is_none_or(|r| r.at_ms <= at_ms) {
        *reading = Some(CreditReading { credit, at_ms });
    }
}

impl Runtime {
    /// Codex reports its limits in its session files, or via `codex app-server` when a custom
    /// `model_provider` leaves rollout rate limits empty. Skipped when Codex is pointed at a
    /// non-native controller (`plan_label` is set), because `app-server` would only report the
    /// unused ChatGPT login's quota.
    pub(super) fn refresh_codex_plan(&mut self) {
        if !self.refresh_accounts || self.plan_label(ProviderId::Codex).is_some() {
            return;
        }
        if let Some(plan) = self.codex_plan.reading() {
            self.note_plan(ProviderId::Codex, plan);
        }
        let now_s = self.host.now_ms() / 1000;
        if let Some(plan) = self.host.latest_codex_plan().filter(|p| self.host.plan_is_current(p, now_s)) {
            self.note_plan(ProviderId::Codex, plan);
            return;
        }
        if !self.avail.iter().any(|a| a.provider == ProviderId::Codex && a.state == crate::domain::availability::State::Ready) {
            return;
        }
        let now = self.host.now_ms();
        if self.codex_plan.asked_ms.is_some_and(|asked| now.saturating_sub(asked) < PLAN_FETCH_EVERY_MS) {
            return;
        }
        let Ok(handle) = tokio::runtime::Handle::try_current() else { return };
        self.codex_plan.asked_ms = Some(now);
        let slot = self.codex_plan.reading.clone();
        let host = self.host.clone();
        let plan_path = self.plan_path.clone();
        handle.spawn(async move {
            if let Some(plan) = host.fetch_codex_plan().await {
                *slot.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(plan.clone());
                if let Some(path) = plan_path {
                    let mut saved = host.load_plans(&path);
                    if saved.get(&ProviderId::Codex) != Some(&plan) {
                        saved.insert(ProviderId::Codex, plan);
                        host.save_plans(&path, &saved);
                    }
                }
            }
        });
    }

    /// Ask for Gemini's quota off the prompt's path, at most every few minutes. On by
    /// default; `JEV_GEMINI_USAGE=off` turns it off. The answer is used whenever it
    /// arrives; until then (or on any failure) the saved reading stands.
    pub(super) fn refresh_gemini_plan(&mut self) {
        if !self.refresh_accounts {
            return;
        }
        if self.host.env("JEV_GEMINI_USAGE").is_some_and(|v| v.trim().eq_ignore_ascii_case("off")) {
            return;
        }
        let now = self.host.now_ms();
        if self.gemini_plan.asked_ms.is_some_and(|asked| now.saturating_sub(asked) < PLAN_FETCH_EVERY_MS) {
            return;
        }
        let Ok(handle) = tokio::runtime::Handle::try_current() else { return };
        self.gemini_plan.asked_ms = Some(now);
        let slot = self.gemini_plan.reading.clone();
        let host = self.host.clone();
        handle.spawn(async move {
            if let Some(plan) = host.fetch_gemini_plan().await {
                *slot.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(plan);
            }
        });
    }

    /// Fetch DeepSeek's balance off the prompt's path when it has a key. The answer lands
    /// in `balance` whenever it arrives; until then (or on any failure) none is shown.
    pub(super) fn refresh_balance(&self) {
        if !self.refresh_accounts {
            return;
        }
        let Some(key) = self.host.env("DEEPSEEK_API_KEY").filter(|k| !k.trim().is_empty()) else { return };
        let Ok(handle) = tokio::runtime::Handle::try_current() else { return };
        let slot = self.balance.clone();
        let host = self.host.clone();
        handle.spawn(async move {
            let asked_ms = host.now_ms();
            if let Some(credit) = host.fetch_credit(key).await {
                store_credit(&slot, credit, asked_ms);
            }
        });
    }

    /// Read DeepSeek's balance now and wait for the answer (the fetch has its own short
    /// timeout). For a process whose first routing decision comes right after its start (the
    /// delegate server), where the background fetch would not have answered yet.
    pub async fn read_credit(&self) {
        let Some(key) = self.host.env("DEEPSEEK_API_KEY").filter(|k| !k.trim().is_empty()) else { return };
        let asked_ms = self.host.now_ms();
        if let Some(credit) = self.host.fetch_credit(key).await {
            self.note_credit(credit, asked_ms);
        }
    }

    /// Record a balance reading taken at `at_ms`.
    pub fn note_credit(&self, credit: Credit, at_ms: u64) {
        store_credit(&self.balance, credit, at_ms);
    }

    pub(super) fn credit_reading(&self, p: ProviderId) -> Option<CreditReading> {
        if p != ProviderId::DeepSeek {
            return None;
        }
        self.balance.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }

    /// Whether the latest balance reading says `p`'s account cannot pay: routing leaves it out
    /// until a reading shows credit again.
    pub fn out_of_credit(&self, p: ProviderId) -> bool {
        self.credit_reading(p).is_some_and(|r| r.empty())
    }

    /// A configured native API account must prove spendable credit before its first route.
    /// A failed balance lookup is uncertainty, not permission to spend. Custom backends use
    /// their own billing policy rather than the public DeepSeek account's balance.
    pub fn credit_unverified(&self, p: ProviderId) -> bool {
        p == ProviderId::DeepSeek && self.fundings.of(p) == crate::domain::funding::Funding::ApiKey
            && self.credit_reading(p).is_none()
    }

    /// Update what a finished turn may have changed: Codex's and Gemini's plan readings,
    /// DeepSeek's balance.
    pub fn after_turn(&mut self, provider: ProviderId) {
        match provider {
            ProviderId::Codex => self.refresh_codex_plan(),
            ProviderId::DeepSeek => self.refresh_balance(),
            ProviderId::Gemini => {
                if let Some(plan) = self.gemini_plan.reading() {
                    self.note_plan(ProviderId::Gemini, plan);
                }
                self.refresh_gemini_plan();
            }
            _ => {}
        }
    }

    /// DeepSeek's remaining balance for display, `$12.34 left`, once the fetch has answered.
    pub fn credit_left(&self, p: ProviderId) -> Option<String> {
        self.credit_reading(p).map(|r| r.credit.text)
    }

    /// A short label for `PLANS` when `p` uses Jitera models (instead of a native subscription
    /// meter): `"jitera"` when Codex's advertised model list includes a `jitera` model or the
    /// host reports a Jitera configuration for Claude/Codex.
    pub fn plan_label(&self, p: ProviderId) -> Option<String> {
        if p == ProviderId::Codex
            && self.avail.iter().any(|a| {
                a.provider == ProviderId::Codex
                    && a.models.as_ref().is_some_and(|ms| ms.iter().any(|m| is_jitera_model_id(m)))
            })
        {
            return Some("jitera".to_string());
        }
        self.host.plan_label(p)
    }

    pub fn note_plan(&mut self, p: ProviderId, plan: PlanUsage) {
        if self.plan.get(&p) == Some(&plan) {
            return;
        }
        self.plan.insert(p, plan);
        if let Some(path) = &self.plan_path {
            self.host.save_plans(path, &self.plan);
        }
    }

    /// Fraction of the plan window used (as the CLI reported it), if a reading exists and
    /// its window has not reset since.
    pub fn plan_utilization(&self, p: ProviderId) -> Option<f64> {
        self.plan_usage(p).map(|u| u.utilization)
    }

    /// Unused allowance about to reset can buy more reasoning on a native subscription.
    /// Keys, custom endpoints and unknown funding never acquire a quota boost.
    pub fn expiring_headroom(&self, p: ProviderId) -> bool {
        self.fundings.of(p).is_native() && self.plan_usage(p).is_some_and(|plan| {
            crate::domain::plan_headroom::expiring_headroom(&plan, self.host.now_ms() / 1000)
        })
    }

    /// The plan window's reading (which window, how much is used), if one exists and its
    /// window has not reset since.
    pub fn plan_usage(&self, p: ProviderId) -> Option<PlanUsage> {
        let now_s = self.host.now_ms() / 1000;
        let fresh = match p {
            ProviderId::Gemini => self.gemini_plan.reading(),
            ProviderId::Codex => self.codex_plan.reading(),
            _ => None,
        };
        fresh.or_else(|| self.plan.get(&p).cloned()).filter(|u| self.host.plan_is_current(u, now_s))
    }
}
