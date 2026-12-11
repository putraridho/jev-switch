//! Integration tests for `jev-chat-io` service & folder browsing.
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

use jev_chat_core::ipc::{ChatMode, ChatPin};
use jev_chat_io::service::ChatServiceHandle;
use jev_chat_io::settings::MemoryChoices;
use std::sync::Arc;
use jev_usage_core::provider::ProviderKey;
use tokio::runtime::Runtime;

/// Points the engine's state folder (`XDG_STATE_HOME`) at a scratch folder for this test
/// binary, so engines started by tests never write into the user's real sessions, usage
/// ledger or logs. Every test that starts an engine calls this first.
fn isolate_state() {
    static STATE: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
    STATE.get_or_init(|| {
        let dir = tempfile::tempdir().unwrap();
        std::env::set_var("XDG_STATE_HOME", dir.path());
        dir
    });
}

#[test]
fn chat_service_updates_mode_pin_workspace_and_lists_dirs() {
    isolate_state();
    let tmp = tempfile::tempdir().unwrap();
    let sub = tmp.path().join("project-a");
    std::fs::create_dir(&sub).unwrap();
    std::fs::create_dir(sub.join("src")).unwrap();
    std::fs::create_dir(sub.join(".hidden")).unwrap();

    let rt = Runtime::new().unwrap();
    let handle = ChatServiceHandle::start(
        tmp.path().to_path_buf(),
        Arc::new(MemoryChoices::default()),
        None,
        rt.handle().clone(),
    );

    let listing = handle
        .list_dirs(Some(sub.to_string_lossy().into_owned()))
        .unwrap();
    assert_eq!(listing.dirs.len(), 1);
    assert!(listing.dirs[0].ends_with("/src"));

    rt.block_on(async {
        let st = handle.set_mode(ChatMode::Plan).await.unwrap();
        assert_eq!(st.mode, ChatMode::Plan);

        let st = handle
            .set_pin(ChatPin::Provider {
                provider: ProviderKey::Codex,
            })
            .await
            .unwrap();
        assert_eq!(
            st.pin,
            ChatPin::Provider {
                provider: ProviderKey::Codex
            }
        );

        let st = handle.set_orchestrate(false).await.unwrap();
        assert!(!st.orchestrate);

        let st = handle
            .set_workspace(sub.to_string_lossy().into_owned())
            .await
            .unwrap();
        assert_eq!(
            st.workspace,
            std::fs::canonicalize(&sub).unwrap().to_string_lossy()
        );
    });
}

#[test]
fn default_workspace_prefers_the_repository_root_and_never_root() {
    use jev_chat_io::service::default_workspace;
    let tmp = tempfile::tempdir().unwrap();
    std::fs::create_dir(tmp.path().join(".git")).unwrap();
    let home = tmp.path().join("home");
    let repo = home.join("repo");
    let sub = repo.join("a/b");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::create_dir(repo.join(".git")).unwrap();
    let plain = home.join("plain");
    std::fs::create_dir(&plain).unwrap();

    assert_eq!(default_workspace(Some(sub), Some(home.clone())), repo);
    assert_eq!(
        default_workspace(Some(plain.clone()), Some(home.clone())),
        plain
    );
    assert_eq!(
        default_workspace(Some("/".into()), Some(home.clone())),
        home
    );
    assert_eq!(default_workspace(None, Some(home.clone())), home);
    assert_eq!(default_workspace(None, None), std::path::PathBuf::from("/"));
    // A home folder kept in git (dotfiles) is not taken for the project.
    std::fs::create_dir(home.join(".git")).unwrap();
    assert_eq!(
        default_workspace(Some(plain.clone()), Some(home.clone())),
        plain
    );
}

#[test]
fn a_session_takes_other_repositories_and_a_new_workspace_starts_without_them() {
    isolate_state();
    let tmp = tempfile::tempdir().unwrap();
    let (front, back) = (tmp.path().join("jev-switch"), tmp.path().join("jev-sync"));
    std::fs::create_dir(&front).unwrap();
    std::fs::create_dir(&back).unwrap();
    let rt = Runtime::new().unwrap();
    let handle = ChatServiceHandle::start(front.clone(), Arc::new(MemoryChoices::default()), None, rt.handle().clone());
    rt.block_on(async {
        let st = handle.set_other_folders(vec![back.to_string_lossy().into_owned()]).await.unwrap();
        assert_eq!(st.other_folders, [std::fs::canonicalize(&back).unwrap().to_string_lossy()]);
        assert!(handle.set_other_folders(vec![tmp.path().join("missing").to_string_lossy().into_owned()]).await.is_err());
        assert_eq!(handle.state().other_folders.len(), 1, "a refused list changes nothing");

        let st = handle.set_workspace(back.to_string_lossy().into_owned()).await.unwrap();
        assert!(st.other_folders.is_empty(), "a new conversation starts in one folder");
    });
}
