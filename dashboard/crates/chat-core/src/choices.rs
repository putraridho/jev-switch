//! The person's chat choices that outlive a session and a restart: the permission mode, the
//! Orchestrate switch and the model pin. A new install starts in Auto mode with Orchestrate
//! on and the router picking the model.

use crate::ipc::{ChatCatalogModel, ChatMode, ChatPin};
use serde::{Deserialize, Serialize};

/// The mode, Orchestrate switch and model pin the chat starts with. Stored as JSON; a key
/// missing from an older file reads as its default.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
pub struct ChatChoices {
    /// The permission mode (Auto on a new install).
    #[serde(default)]
    pub mode: ChatMode,
    /// Whether turns delegate to workers (on for a new install).
    #[serde(default = "default_orchestrate")]
    pub orchestrate: bool,
    /// The model pin (the router picks on a new install).
    #[serde(default)]
    pub pin: ChatPin,
}

/// Serde's default for [`ChatChoices::orchestrate`].
fn default_orchestrate() -> bool {
    true
}

impl Default for ChatChoices {
    fn default() -> Self {
        Self {
            mode: ChatMode::default(),
            orchestrate: default_orchestrate(),
            pin: ChatPin::default(),
        }
    }
}

impl ChatChoices {
    /// The same choices with a pinned model the catalog no longer lists replaced by a pin
    /// to its provider, so a saved pin never points at a model that cannot run.
    pub fn fitted(self, models: &[ChatCatalogModel]) -> Self {
        let pin = match self.pin {
            ChatPin::Model { provider, model }
                if !models
                    .iter()
                    .any(|m| m.provider == provider && m.id == model) =>
            {
                ChatPin::Provider { provider }
            }
            pin => pin,
        };
        Self { pin, ..self }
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

    #[test]
    fn a_new_install_is_auto_with_orchestrate_on_and_no_pin() {
        let choices = ChatChoices::default();
        assert_eq!(choices.mode, ChatMode::Auto);
        assert!(choices.orchestrate);
        assert_eq!(choices.pin, ChatPin::Auto);
    }

    #[test]
    fn a_pinned_model_the_catalog_dropped_falls_back_to_its_provider() {
        let models = vec![ChatCatalogModel {
            provider: ProviderKey::Claude,
            id: "claude-opus-5-5".into(),
        }];
        let pinned = |model: &str| ChatChoices {
            pin: ChatPin::Model {
                provider: ProviderKey::Claude,
                model: model.into(),
            },
            ..ChatChoices::default()
        };
        assert_eq!(
            pinned("claude-opus-5-5").fitted(&models),
            pinned("claude-opus-5-5")
        );
        assert_eq!(
            pinned("claude-opus-3").fitted(&models).pin,
            ChatPin::Provider {
                provider: ProviderKey::Claude
            }
        );
        let provider = ChatChoices {
            pin: ChatPin::Provider {
                provider: ProviderKey::Codex,
            },
            ..ChatChoices::default()
        };
        assert_eq!(provider.clone().fitted(&models), provider);
    }
}
