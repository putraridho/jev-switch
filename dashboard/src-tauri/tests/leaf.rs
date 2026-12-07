//! Shell leaf modules: autostart, tray icon, CLI, local time, the chat's saved choices.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::disallowed_types,
    clippy::disallowed_macros
)]

use jev_dashboard::{autostart, chat_choices, cli, tray_icon};
use jev_usage_core::assess::Severity;

#[test]
fn desktop_entry_quotes_the_executable() {
    let entry = autostart::desktop_entry(r#"/opt/Flashboard "$HOME/bin"/jev-dashboard"#);
    assert!(entry.contains("Name=Flashboard"));
    assert!(entry.contains("--hidden"));
    // `"`, `$` and `\` are backslash-escaped inside the double quotes.
    assert!(entry.contains("Exec=\""));
    assert!(entry.contains("\\\""));
    assert!(entry.contains("\\$"));
}

#[test]
fn cli_parses_hidden_anywhere() {
    assert!(!cli::parse([].into_iter()).hidden);
    assert!(cli::parse(["--hidden".to_owned()].into_iter()).hidden);
    assert!(cli::parse(["x".to_owned(), "--hidden".to_owned()].into_iter()).hidden);
    assert!(!cli::parse(["--Hidden".to_owned()].into_iter()).hidden);
}

#[test]
fn tray_icon_render_is_deterministic_and_sized() {
    for step in [0_u8, 10, 20] {
        for level in [
            Severity::Ok,
            Severity::Warn,
            Severity::Critical,
            Severity::Unknown,
        ] {
            let spec = tray_icon::IconSpec {
                used_step: step,
                level,
            };
            let a = tray_icon::render(spec, 64);
            let b = tray_icon::render(spec, 64);
            assert_eq!(a.len(), 64 * 64 * 4);
            assert_eq!(a, b);
        }
    }
}

#[test]
fn the_chat_choices_file_starts_at_the_defaults_and_keeps_every_change() {
    use jev_chat_core::choices::ChatChoices;
    use jev_chat_core::ipc::{ChatMode, ChatPin};
    use jev_chat_io::settings::ChoicesStore;
    use jev_usage_core::provider::ProviderKey;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(chat_choices::FILE_NAME);
    let store = chat_choices::JsonChoicesStore::new(path.clone());
    // No file yet: Auto mode, Orchestrate on, no pin.
    assert_eq!(store.load(), ChatChoices::default());

    let chosen = ChatChoices {
        mode: ChatMode::Edit,
        orchestrate: false,
        pin: ChatPin::Model {
            provider: ProviderKey::Codex,
            model: "gpt-6.1-sol".into(),
        },
    };
    store.save(&chosen);
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        r#"{"mode":"edit","orchestrate":false,"pin":{"kind":"model","provider":"codex","model":"gpt-6.1-sol"}}"#
    );
    assert_eq!(store.load(), chosen);
    assert_eq!(
        chat_choices::JsonChoicesStore::new(path.clone()).load(),
        chosen,
        "a restart reads what was saved"
    );

    // A file written before a key existed reads that key as its default.
    std::fs::write(&path, "{}").unwrap();
    assert_eq!(store.load(), ChatChoices::default());
    std::fs::write(&path, r#"{"mode":"plan"}"#).unwrap();
    assert_eq!(
        store.load(),
        ChatChoices {
            mode: ChatMode::Plan,
            ..ChatChoices::default()
        }
    );

    // An unreadable file is set aside and the defaults apply.
    std::fs::write(&path, "not json").unwrap();
    assert_eq!(store.load(), ChatChoices::default());
    assert!(dir.path().join("chat.json.invalid").exists());
}
