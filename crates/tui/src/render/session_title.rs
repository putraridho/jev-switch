//! Automatic session names, the model-written title, and the "where we left off" line shown
//! on resume.

use crate::render::{human_duration, truncate_to_width};

pub const MAX_TITLE_COLUMNS: usize = 40;

/// Longest title kept from the model's answer, in characters.
pub const MAX_GENERATED_CHARS: usize = 60;
/// How much of the first prompt and of the reply the title call is shown.
const PROMPT_CHARS: usize = 2_000;
const REPLY_CHARS: usize = 1_000;

/// What the title model is told. A tab has room for a glance, so the title says what was
/// wanted and what came of it in as few words as still read as a sentence.
pub const TITLE_SYSTEM: &str = "You name coding sessions. Reply with only a title of 2 to 5 words in \
sentence case that says what the user wanted done and what the reply did about it: no quotes, no \
trailing punctuation, no preamble, no markdown. Write it in the language the user wrote in.";

fn head(text: &str, chars: usize) -> String {
    let trimmed = text.trim();
    let mut out: String = trimmed.chars().take(chars).collect();
    if out.len() < trimmed.len() {
        out.push('…');
    }
    out
}

/// What the title model is asked: the first prompt and the start of the first reply, so the
/// title can say both what was asked and what came of it.
pub fn title_request(prompt: &str, reply: &str) -> String {
    let mut text = format!("Name this coding session.\n\nFirst message from the user:\n\"\"\"\n{}\n\"\"\"\n", head(prompt, PROMPT_CHARS));
    if !reply.trim().is_empty() {
        text.push_str("\nStart of the assistant's reply:\n\"\"\"\n");
        text.push_str(&head(reply, REPLY_CHARS));
        text.push_str("\n\"\"\"\n");
    }
    text
}

/// The title from the model's answer: its first non-empty line without a `Title:` label,
/// markdown marks, quotes or a trailing full stop. `None` when nothing usable is left or the
/// answer is far too long to be a title (the model ignored the instructions).
pub fn clean_title(raw: &str) -> Option<String> {
    let line = raw.lines().map(str::trim).find(|l| !l.is_empty())?;
    let line = line.strip_prefix("Title:").or_else(|| line.strip_prefix("title:")).unwrap_or(line);
    let line = line.trim_matches(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '`' | '*' | '#' | '“' | '”' | '‘' | '’'));
    let line = line.trim_end_matches(['.', '!', ':', ';', ',']).trim();
    if line.is_empty() || line.chars().count() > MAX_GENERATED_CHARS * 2 {
        return None;
    }
    if line.chars().count() <= MAX_GENERATED_CHARS {
        return Some(line.to_owned());
    }
    let cut: String = line.chars().take(MAX_GENERATED_CHARS).collect();
    let cut = cut.rfind(' ').map_or(cut.as_str(), |at| &cut[..at]);
    Some(format!("{}…", cut.trim_end_matches([',', ';', ':']).trim_end()))
}

/// Polite openers that say nothing about the task.
const FILLER: [&str; 8] = ["please ", "can you ", "could you ", "would you ", "i want you to ", "i need you to ", "i want to ", "let's "];

/// A short name from the first message: its first sentence without polite openers, the
/// first letter capitalised, cut at [`MAX_TITLE_COLUMNS`] columns. Empty for a message with
/// no words (a slash command is not a title).
pub fn auto_title(first_message: &str) -> String {
    let text = crate::render::clean(first_message);
    let text = text.trim();
    if text.starts_with('/') {
        return String::new();
    }
    let sentence = text.split(['\n', '.', '?', '!']).map(str::trim).find(|s| !s.is_empty()).unwrap_or("");
    let mut s = sentence.to_string();
    loop {
        let lower = s.to_lowercase();
        match FILLER.iter().find(|f| lower.starts_with(*f)) {
            Some(f) if s.len() > f.len() => s = s[f.len()..].trim_start().to_string(),
            _ => break,
        }
    }
    let mut cs = s.chars();
    let titled = cs.next().map(|c| c.to_uppercase().collect::<String>() + cs.as_str()).unwrap_or_default();
    truncate_to_width(&titled, MAX_TITLE_COLUMNS)
}

/// What a resumed session shows first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecapFacts {
    pub title: String,
    pub last_message: String,
    pub turns: usize,
    pub files_changed: usize,
    pub idle_ms: u64,
}

/// `Resuming "Parser fix": 12 turns, 3 files changed, 2h ago. Last: fix the lexer test`.
pub fn recap_line(f: &RecapFacts) -> String {
    let title = if f.title.is_empty() { "an untitled session".to_string() } else { format!("\"{}\"", f.title) };
    let mut parts = vec![format!("{} turn{}", f.turns, if f.turns == 1 { "" } else { "s" })];
    if f.files_changed > 0 {
        parts.push(format!("{} file{} changed", f.files_changed, if f.files_changed == 1 { "" } else { "s" }));
    }
    parts.push(format!("{} ago", human_duration(f.idle_ms)));
    let last = f.last_message.split_whitespace().collect::<Vec<_>>().join(" ");
    let last = if last.is_empty() { String::new() } else { format!(". Last: {}", truncate_to_width(&last, 60)) };
    format!("Resuming {title}: {}{last}", parts.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_from_first_messages() {
        for (msg, want) in [
            ("fix the parser bug", "Fix the parser bug"),
            ("Please can you fix the parser bug. Then the lexer.", "Fix the parser bug"),
            ("can you   explain this?", "Explain this"),
            ("please", "Please"),
            ("/model codex", ""),
            ("", ""),
            ("\n\nrefactor the router\nand more", "Refactor the router"),
            ("add a really long description of everything that the new feature should do", "Add a really long description of everyt…"),
        ] {
            assert_eq!(auto_title(msg), want, "{msg:?}");
        }
    }

    #[test]
    fn generated_answers_are_cleaned_into_titles() {
        for (raw, want) in [
            ("Fix the parser bug\n", Some("Fix the parser bug")),
            ("\n  \"Add dark mode toggle.\"  ", Some("Add dark mode toggle")),
            ("Title: **Speed up the test suite**", Some("Speed up the test suite")),
            ("# Rename the router crate\nmore text", Some("Rename the router crate")),
            ("“Perbaiki bug login”", Some("Perbaiki bug login")),
            ("", None),
            ("  \n \"\" ", None),
        ] {
            assert_eq!(clean_title(raw).as_deref(), want, "{raw:?}");
        }
    }

    #[test]
    fn long_generated_titles_are_cut_at_a_word_or_rejected() {
        let long = "Investigate why the usage dashboard shows stale numbers after a manual refresh";
        let got = clean_title(long).unwrap();
        assert!(got.ends_with('…') && got.chars().count() <= MAX_GENERATED_CHARS + 1, "{got}");
        assert!(!got.contains("refre"), "cut at a word: {got}");
        assert_eq!(clean_title(&"word ".repeat(40)), None);
    }

    #[test]
    fn the_title_request_carries_a_bounded_prompt_and_reply() {
        let req = title_request(&"x".repeat(5_000), "Sure, here is the plan");
        assert!(req.contains(&format!("{}…", "x".repeat(PROMPT_CHARS))));
        assert!(req.contains("Start of the assistant's reply"));
        assert!(!title_request("fix it", "  ").contains("assistant's reply"));
    }

    #[test]
    fn recap_forms() {
        let f = RecapFacts { title: "Parser fix".into(), last_message: "fix the\nlexer test".into(), turns: 12, files_changed: 3, idle_ms: 7_200_000 };
        assert_eq!(recap_line(&f), "Resuming \"Parser fix\": 12 turns, 3 files changed, 2h00m ago. Last: fix the lexer test");
        let bare = RecapFacts { title: String::new(), last_message: String::new(), turns: 1, files_changed: 0, idle_ms: 5_000 };
        assert_eq!(recap_line(&bare), "Resuming an untitled session: 1 turn, 5s ago");
    }
}
