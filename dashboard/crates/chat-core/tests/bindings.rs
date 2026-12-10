//! The TypeScript bindings of `jev-chat-core` in `dashboard/src/lib/ipc/chat-bindings/` match
//! the Rust types (compared with whitespace and prettier's punctuation ignored). To write
//! them: `JEV_WRITE_BINDINGS=1 cargo test -p jev-chat-core --features bindings`, then
//! `pnpm --dir dashboard exec prettier --write src/lib/ipc/chat-bindings`.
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

#[cfg(feature = "bindings")]
mod bindings {
    use jev_chat_core::ipc::{
        ChatAttachResult, ChatAttachment, ChatAttachmentKind, ChatBackgroundSession,
        ChatCatalogModel, ChatDecision, ChatDirListing, ChatEdit, ChatEvent, ChatHistoryEntry,
        ChatElicitationAction, ChatElicitationField, ChatElicitationPrompt, ChatElicitationReply,
        ChatElicitationValue, ChatFieldKind, ChatHistoryPage, ChatMessage, ChatMode,
        ChatPermissionPrompt, ChatPermissionReply, ChatPin,
        ChatProviderStatus, ChatQueuedMessage, ChatRole, ChatRouteInfo, ChatSessionMark,
        ChatSessionState, ChatToolCall, ChatTurnStatus, ChatUsage,
    };
    use jev_chat_core::workspace::{
        McpAddRequest, McpEnvVar, McpGroup, McpHealth, McpList, McpOrigin, McpPresence, McpScope,
        McpServerView, McpTargetPreview, McpTransport, PermissionGroup, PermissionList,
        PermissionRemoved, PermissionRequest, PermissionRuleView, SkillList, SkillPreview,
        SkillRegistryEntry, SkillScope, SkillSource, SkillTarget, SkillView, WorkspaceOutcome,
    };
    use std::path::PathBuf;
    use ts_rs::TS;

    fn bindings_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../src/lib/ipc/chat-bindings")
    }

    fn export_one<T: TS + 'static>(out: &mut Vec<(String, String)>) {
        let name = format!("{}.ts", T::ident(&ts_rs::Config::new()));
        let mut text = T::export_to_string(&ts_rs::Config::new()).unwrap().replace(
            "import type { ProviderKey } from \"./ProviderKey\";",
            "import type { ProviderKey } from \"../bindings/ProviderKey\";",
        );
        while let Some(start) = text.find("Array<") {
            let after = &text[start + 6..];
            let Some(end) = after.find('>') else { break };
            let inner = &after[..end];
            let replaced = format!("{inner}[]");
            text = format!("{}{}{}", &text[..start], replaced, &after[end + 1..]);
        }
        for banned in [
            "any",
            "unknown",
            "never",
            "bigint",
            "object",
            "Function",
            "undefined",
        ] {
            assert!(
                !text.contains(&format!(": {banned}")),
                "{name} contains banned TS type `{banned}`:\n{text}"
            );
        }
        out.push((name, text));
    }

    #[test]
    fn export_chat_bindings() {
        let mut files = Vec::new();
        export_one::<ChatMode>(&mut files);
        export_one::<ChatPin>(&mut files);
        export_one::<ChatRole>(&mut files);
        export_one::<ChatTurnStatus>(&mut files);
        export_one::<ChatDecision>(&mut files);
        export_one::<ChatEdit>(&mut files);
        export_one::<ChatToolCall>(&mut files);
        export_one::<ChatRouteInfo>(&mut files);
        export_one::<ChatUsage>(&mut files);
        export_one::<ChatAttachmentKind>(&mut files);
        export_one::<ChatAttachment>(&mut files);
        export_one::<ChatAttachResult>(&mut files);
        export_one::<ChatHistoryEntry>(&mut files);
        export_one::<ChatHistoryPage>(&mut files);
        export_one::<ChatMessage>(&mut files);
        export_one::<ChatPermissionPrompt>(&mut files);
        export_one::<ChatPermissionReply>(&mut files);
        export_one::<ChatElicitationPrompt>(&mut files);
        export_one::<ChatElicitationField>(&mut files);
        export_one::<ChatFieldKind>(&mut files);
        export_one::<ChatElicitationAction>(&mut files);
        export_one::<ChatElicitationValue>(&mut files);
        export_one::<ChatElicitationReply>(&mut files);
        export_one::<ChatProviderStatus>(&mut files);
        export_one::<ChatCatalogModel>(&mut files);
        export_one::<ChatDirListing>(&mut files);
        export_one::<ChatSessionState>(&mut files);
        export_one::<ChatEvent>(&mut files);
        export_one::<ChatQueuedMessage>(&mut files);
        export_one::<ChatBackgroundSession>(&mut files);
        export_one::<ChatSessionMark>(&mut files);
        export_one::<McpScope>(&mut files);
        export_one::<McpOrigin>(&mut files);
        export_one::<McpGroup>(&mut files);
        export_one::<McpTransport>(&mut files);
        export_one::<McpHealth>(&mut files);
        export_one::<McpPresence>(&mut files);
        export_one::<McpServerView>(&mut files);
        export_one::<McpList>(&mut files);
        export_one::<McpEnvVar>(&mut files);
        export_one::<McpTargetPreview>(&mut files);
        export_one::<McpAddRequest>(&mut files);
        export_one::<SkillScope>(&mut files);
        export_one::<SkillView>(&mut files);
        export_one::<SkillList>(&mut files);
        export_one::<SkillSource>(&mut files);
        export_one::<SkillTarget>(&mut files);
        export_one::<SkillPreview>(&mut files);
        export_one::<SkillRegistryEntry>(&mut files);
        export_one::<PermissionGroup>(&mut files);
        export_one::<PermissionRuleView>(&mut files);
        export_one::<PermissionList>(&mut files);
        export_one::<PermissionRequest>(&mut files);
        export_one::<PermissionRemoved>(&mut files);
        export_one::<WorkspaceOutcome<()>>(&mut files);

        let dir = bindings_dir();
        if std::env::var_os("JEV_WRITE_BINDINGS").is_some() {
            std::fs::create_dir_all(&dir).unwrap();
            for (name, text) in &files {
                std::fs::write(dir.join(name), text).unwrap();
            }
            return;
        }
        let mut stale = Vec::new();
        for (name, text) in &files {
            let on_disk = std::fs::read_to_string(dir.join(name)).unwrap_or_default();
            if normalized(&on_disk) != normalized(text) {
                stale.push(name.clone());
            }
        }
        let mut expected: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        expected.sort_unstable();
        let mut present: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".ts"))
            .collect();
        present.sort();
        assert_eq!(present, expected, "a binding file is missing or left over");
        assert!(
            stale.is_empty(),
            "out of date (see this file's header to regenerate): {stale:?}"
        );
    }

    /// The text without what prettier changes: whitespace, `;` for `,`, trailing commas, a
    /// leading `|` and the parentheses around an array's element type.
    fn normalized(text: &str) -> String {
        let mut out: String = text
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect::<String>()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        out = out.replace(';', ",");
        for (from, to) in [(",}", "}"), (",]", "]"), ("=|", "="), (",)", ")")] {
            while out.contains(from) {
                out = out.replace(from, to);
            }
        }
        unquote_keys(out.trim_end_matches(','))
    }

    /// `"kind":` as prettier writes it: `kind:`.
    fn unquote_keys(text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find('"') {
            out.push_str(&rest[..at]);
            let after = &rest[at + 1..];
            let ident = after
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(after.len());
            if ident > 0 && after[ident..].starts_with("\":") {
                out.push_str(&after[..ident]);
                rest = &after[ident + 1..];
            } else {
                out.push('"');
                rest = after;
            }
        }
        out.push_str(rest);
        out
    }
}
