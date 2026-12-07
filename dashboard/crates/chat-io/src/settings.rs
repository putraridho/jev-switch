//! The chat settings (mode, pin, orchestrate): where they are saved between sessions and
//! restarts ([`ChoicesStore`]), and the changes the engine has not had yet.
//!
//! Settings the person changed while the engine was busy booting or running a turn are kept
//! here and handed to the engine the next time it is free, before the next turn starts, the
//! way jev-code keeps a `/model` typed during a turn for the next one. Nothing is reapplied
//! when nothing changed: `Engine::set_pin` lifts the reroute block on the provider it pins,
//! so a pin is sent only when the person chose one.

use crate::engine_bridge::{to_engine_mode, to_engine_pin, EngineHandle};
use jev_chat_core::choices::ChatChoices;
use jev_chat_core::ipc::{ChatMode, ChatPin};
use std::sync::{Mutex, PoisonError};

/// Where the person's chat choices are kept between sessions and restarts. Synchronous and
/// may do file IO: the service calls `save` off the async runtime.
pub trait ChoicesStore: Send + Sync {
    /// The saved choices; defaults (Auto mode, Orchestrate on, no pin) when none are saved
    /// or they cannot be read.
    fn load(&self) -> ChatChoices;
    /// Replaces the saved choices. A failure keeps the old ones; the chat carries on.
    fn save(&self, choices: &ChatChoices);
}

/// Choices kept in memory only, for as long as the app runs: the fallback when the app has
/// no folder to save in, and the store tests use.
#[derive(Debug, Default)]
pub struct MemoryChoices(Mutex<ChatChoices>);

impl MemoryChoices {
    /// A store that starts with `choices` saved.
    pub fn new(choices: ChatChoices) -> Self {
        Self(Mutex::new(choices))
    }
}

impl ChoicesStore for MemoryChoices {
    fn load(&self) -> ChatChoices {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn save(&self, choices: &ChatChoices) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = choices.clone();
    }
}

/// The engine's settings the chat tab can change.
pub trait EngineSettings {
    /// The permission mode of the next turn.
    fn apply_mode(&mut self, mode: ChatMode);
    /// The person's own model pin.
    fn apply_pin(&mut self, pin: &ChatPin);
    /// Whether turns delegate to workers.
    fn apply_orchestrate(&mut self, on: bool);
}

impl EngineSettings for EngineHandle {
    fn apply_mode(&mut self, mode: ChatMode) {
        self.set_mode(to_engine_mode(mode));
    }

    fn apply_pin(&mut self, pin: &ChatPin) {
        self.set_pin(to_engine_pin(pin));
    }

    fn apply_orchestrate(&mut self, on: bool) {
        self.set_orchestrate(on);
    }
}

/// The changes the engine has not had yet; the latest of each setting wins.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PendingSettings {
    mode: Option<ChatMode>,
    pin: Option<ChatPin>,
    orchestrate: Option<bool>,
}

impl PendingSettings {
    /// Keeps a mode change.
    pub fn mode(&mut self, mode: ChatMode) {
        self.mode = Some(mode);
    }

    /// Keeps a pin change.
    pub fn pin(&mut self, pin: ChatPin) {
        self.pin = Some(pin);
    }

    /// Keeps an orchestrate change.
    pub fn orchestrate(&mut self, on: bool) {
        self.orchestrate = Some(on);
    }

    /// True when the engine has every change already.
    pub fn is_empty(&self) -> bool {
        self.mode.is_none() && self.pin.is_none() && self.orchestrate.is_none()
    }

    /// Hands every kept change to `engine`.
    pub fn apply_to(self, engine: &mut impl EngineSettings) {
        if let Some(mode) = self.mode {
            engine.apply_mode(mode);
        }
        if let Some(pin) = &self.pin {
            engine.apply_pin(pin);
        }
        if let Some(on) = self.orchestrate {
            engine.apply_orchestrate(on);
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::disallowed_types,
    clippy::disallowed_macros
)]
mod tests {
    use super::*;
    use jev_usage_core::provider::ProviderKey;

    #[derive(Default)]
    struct Recorder(Vec<String>);

    impl EngineSettings for Recorder {
        fn apply_mode(&mut self, mode: ChatMode) {
            self.0.push(format!("mode {mode:?}"));
        }
        fn apply_pin(&mut self, pin: &ChatPin) {
            self.0.push(format!("pin {pin:?}"));
        }
        fn apply_orchestrate(&mut self, on: bool) {
            self.0.push(format!("orchestrate {on}"));
        }
    }

    #[test]
    fn only_what_changed_reaches_the_engine_and_the_latest_wins() {
        let mut pending = PendingSettings::default();
        assert!(pending.is_empty());
        pending.mode(ChatMode::Ask);
        pending.mode(ChatMode::Plan);
        assert!(!pending.is_empty());
        let mut engine = Recorder::default();
        pending.apply_to(&mut engine);
        assert_eq!(
            engine.0,
            ["mode Plan"],
            "no pin is sent when none was chosen"
        );

        let mut pending = PendingSettings::default();
        pending.pin(ChatPin::Provider {
            provider: ProviderKey::Codex,
        });
        pending.orchestrate(true);
        let mut engine = Recorder::default();
        pending.apply_to(&mut engine);
        assert_eq!(engine.0.len(), 2);
        assert!(engine.0[0].starts_with("pin Provider"));
        assert_eq!(engine.0[1], "orchestrate true");
    }
}
