//! The service's provider statuses, model catalog and pin as Chat's picker: the wire
//! types (`ChatPin`, `ChatProviderStatus`, `ChatCatalogModel`) stay in this module.

use jev_chat_core::ipc::{ChatCatalogModel, ChatMode, ChatPin, ChatProviderStatus};
use jev_usage_core::provider::ProviderKey;
use jev_usage_core::text::provider_name;

use crate::application::ports::{Mode, Standing};
use crate::domain::pick::{Catalog, CatalogProvider, Pin};

/// The provider a name in the composer picks.
pub fn provider_key(name: &str) -> Option<ProviderKey> {
    ProviderKey::ALL.into_iter().find(|key| provider_name(*key).eq_ignore_ascii_case(name))
}

/// The service's word for a mode.
pub fn chat_mode(mode: Mode) -> ChatMode {
    match mode {
        Mode::Ask => ChatMode::Ask,
        Mode::Edit => ChatMode::Edit,
        Mode::Plan => ChatMode::Plan,
        Mode::Auto => ChatMode::Auto,
    }
}

/// Chat's word for a mode.
pub fn mode_of(mode: ChatMode) -> Mode {
    match mode {
        ChatMode::Ask => Mode::Ask,
        ChatMode::Edit => Mode::Edit,
        ChatMode::Plan => Mode::Plan,
        ChatMode::Auto => Mode::Auto,
    }
}

/// The pin as the service takes it; `None` when a name is no provider (nothing to pin).
pub fn chat_pin(pin: &Pin) -> Option<ChatPin> {
    Some(match pin {
        Pin::Auto => ChatPin::Auto,
        Pin::Provider(name) => ChatPin::Provider { provider: provider_key(name)? },
        Pin::Model { provider, id } => ChatPin::Model { provider: provider_key(provider)?, model: id.to_string() },
    })
}

/// The pin the service keeps.
pub fn pin_of(pin: &ChatPin) -> Pin {
    match pin {
        ChatPin::Auto => Pin::Auto,
        ChatPin::Provider { provider } => Pin::Provider(provider_name(*provider).into()),
        ChatPin::Model { provider, model } => Pin::Model { provider: provider_name(*provider).into(), id: model.as_str().into() },
    }
}

/// The choices the composer starts from.
pub fn standing(mode: ChatMode, pin: &ChatPin, orchestrate: bool) -> Standing {
    Standing { pin: pin_of(pin), mode: mode_of(mode), orchestrate }
}

/// The picker's providers: every one the service reports on, with the models the catalog
/// lists for it; the pin in force.
pub fn catalog(pin: &ChatPin, statuses: &[ChatProviderStatus], models: &[ChatCatalogModel]) -> Catalog {
    let providers = statuses
        .iter()
        .map(|status| CatalogProvider {
            name: provider_name(status.provider).into(),
            ready: status.ready,
            detail: status.detail.as_str().into(),
            plan: status.plan.as_deref().filter(|plan| !plan.is_empty()).map(Into::into),
            models: models.iter().filter(|m| m.provider == status.provider).map(|m| m.id.as_str().into()).collect(),
        })
        .collect();
    Catalog { pin: pin_of(pin), providers }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pin_round_trips_through_the_service() {
        for pin in [
            Pin::Auto,
            Pin::Provider("Claude".into()),
            Pin::Model { provider: "Codex".into(), id: "gpt-6".into() },
        ] {
            let wire = chat_pin(&pin).expect("a known provider");
            assert_eq!(pin_of(&wire), pin);
        }
        assert_eq!(chat_pin(&Pin::Provider("Nobody".into())), None);
    }

    #[test]
    fn modes_round_trip() {
        for mode in Mode::ALL {
            assert_eq!(mode_of(chat_mode(mode)), mode);
        }
    }

    #[test]
    fn the_catalog_lists_each_providers_models_and_readiness() {
        let status = |provider, ready, detail: &str, plan: Option<&str>| ChatProviderStatus { provider, ready, detail: detail.into(), plan: plan.map(Into::into) };
        let statuses = [status(ProviderKey::Claude, true, "ready", Some("Max 5x")), status(ProviderKey::DeepSeek, false, "no API key", None)];
        let models = [
            ChatCatalogModel { provider: ProviderKey::Claude, id: "claude-opus-5-5".into() },
            ChatCatalogModel { provider: ProviderKey::DeepSeek, id: "deepseek-chat".into() },
            ChatCatalogModel { provider: ProviderKey::Claude, id: "claude-sonnet-5-5".into() },
        ];
        let made = catalog(&ChatPin::Provider { provider: ProviderKey::Claude }, &statuses, &models);
        assert_eq!(made.pin, Pin::Provider("Claude".into()));
        assert_eq!(made.providers.len(), 2);
        assert_eq!(made.providers[0].models.iter().map(|m| &**m).collect::<Vec<_>>(), ["claude-opus-5-5", "claude-sonnet-5-5"]);
        assert_eq!(made.providers[0].plan.as_deref(), Some("Max 5x"));
        assert!(!made.providers[1].ready);
        assert_eq!(&*made.providers[1].detail, "no API key");
    }
}
