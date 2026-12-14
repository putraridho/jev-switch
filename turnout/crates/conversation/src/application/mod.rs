//! Conversation ports and pure slash-command filtering rules.

use crate::domain::{CenterColumnModel, CommandMenuEntry};

/// Port supplying the active session's center conversation and composer state.
pub trait ConversationSource: Send + Sync {
    /// Reads the current conversation and composer state.
    fn load_center(&self) -> CenterColumnModel;
}

/// Filters `entries` by a typed slash query (e.g. `"/com"`), keeping group headers only when at
/// least one command in that group matches. Empty or `"/"` returns every entry unchanged.
pub fn filter_command_entries(entries: &[CommandMenuEntry], query: &str) -> Vec<CommandMenuEntry> {
    let needle = query.trim().trim_start_matches('/').to_ascii_lowercase();
    if needle.is_empty() {
        return entries.to_vec();
    }
    let mut out = Vec::new();
    let mut pending_group: Option<String> = None;
    let mut first_hit = true;
    for entry in entries {
        match entry {
            CommandMenuEntry::Group(title) => pending_group = Some(title.clone()),
            CommandMenuEntry::Command { label, hint, command, .. } => {
                let matches = command.to_ascii_lowercase().contains(&needle)
                    || label.to_ascii_lowercase().contains(&needle)
                    || hint.to_ascii_lowercase().contains(&needle);
                if matches {
                    if let Some(group) = pending_group.take() {
                        out.push(CommandMenuEntry::Group(group));
                    }
                    out.push(CommandMenuEntry::Command {
                        label: label.clone(),
                        hint: hint.clone(),
                        command: command.clone(),
                        active: first_hit,
                    });
                    first_hit = false;
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_command_entries_drops_empty_groups_and_highlights_first_match() {
        let entries = vec![
            CommandMenuEntry::Group("This chat".into()),
            CommandMenuEntry::Command { label: "Compact the chat".into(), hint: String::new(), command: "/compact".into(), active: false },
            CommandMenuEntry::Group("Changes".into()),
            CommandMenuEntry::Command { label: "Review what changed".into(), hint: String::new(), command: "/diff".into(), active: true },
        ];
        let filtered = filter_command_entries(&entries, "/diff");
        assert_eq!(
            filtered,
            vec![
                CommandMenuEntry::Group("Changes".into()),
                CommandMenuEntry::Command { label: "Review what changed".into(), hint: String::new(), command: "/diff".into(), active: true },
            ]
        );
    }
}
