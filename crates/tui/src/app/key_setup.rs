//! `jev-code key` and the first-start question: put a Jev key in the key file without editing
//! it by hand. The key is optional (without one each turn is judged by the local rules), so the
//! first start asks once, and a skip is remembered so it never asks again.

use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};

use jev_shared::infrastructure::env_file;

/// The setting the key is saved under: TypeSafe's Jev key.
const KEY_NAME: &str = "JEV_API_KEY";
/// Either name the Jev client reads the key from.
const KEY_NAMES: [&str; 2] = ["TYPESAFE_API_KEY", KEY_NAME];
/// The file in the state folder that records the first-start question was asked.
const ASKED_MARKER: &str = "key-question-asked";

/// What someone typed when asked for a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// Nothing: leave the key out.
    Skip,
    /// A key to save.
    Key(String),
    /// Not something a key can be; the reason says why.
    Invalid(&'static str),
}

impl Answer {
    /// Read a typed or pasted answer. Surrounding spaces are dropped; a key cannot hold spaces,
    /// quotes or control characters, because the key file keeps one `NAME=value` per line.
    pub fn parse(input: &str) -> Self {
        let key = input.trim();
        if key.is_empty() {
            return Self::Skip;
        }
        if key.chars().any(|c| c.is_whitespace() || c.is_control() || c == '"' || c == '\'') {
            return Self::Invalid("a key has no spaces, quotes or line breaks");
        }
        Self::Key(key.to_string())
    }
}

/// Whether the first start should ask for a key: only in an interactive session, when no key is
/// set anywhere, there is no key file yet, and the question was not asked before.
pub fn should_ask(interactive: bool, key_set: bool, key_file_exists: bool, asked_before: bool) -> bool {
    interactive && !key_set && !key_file_exists && !asked_before
}

/// The name this program was started as (`kael` or `jev-code`), for the hints it prints.
fn program_name() -> String {
    std::env::args()
        .next()
        .and_then(|a| Path::new(&a).file_stem().map(|s| s.to_string_lossy().into_owned()))
        .filter(|n| n == "kael" || n == "jev-code")
        .unwrap_or_else(|| "jev-code".into())
}

fn key_is_set() -> bool {
    KEY_NAMES.iter().any(|n| env_file::lookup(n).is_some())
}

fn marker() -> Option<PathBuf> {
    jev_shared::infrastructure::jsonl_log::state_dir().map(|d| d.join(ASKED_MARKER))
}

/// The key file as the person would write it: `~` for the home folder.
fn shown(path: &Path) -> String {
    let text = path.display().to_string();
    match std::env::var("HOME").ok().filter(|h| !h.is_empty()) {
        Some(home) if text.starts_with(&home) => format!("~{}", &text[home.len()..]),
        _ => text,
    }
}

/// Read one line without showing it: the terminal is put in raw mode so nothing echoes.
/// `None` when the person pressed Ctrl-C or Esc.
fn read_hidden() -> std::io::Result<Option<String>> {
    use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
    crossterm::terminal::enable_raw_mode()?;
    let read = || -> std::io::Result<Option<String>> {
        let mut typed = String::new();
        loop {
            match event::read()? {
                Event::Key(key) if key.kind != KeyEventKind::Release => match key.code {
                    KeyCode::Enter => return Ok(Some(typed)),
                    KeyCode::Esc => return Ok(None),
                    KeyCode::Char('c' | 'd') if key.modifiers.contains(KeyModifiers::CONTROL) => return Ok(None),
                    KeyCode::Backspace => {
                        typed.pop();
                    }
                    KeyCode::Char(c) => typed.push(c),
                    _ => {}
                },
                Event::Paste(text) => typed.push_str(&text),
                _ => {}
            }
        }
    };
    let answer = read();
    let _ = crossterm::terminal::disable_raw_mode();
    eprintln!();
    answer
}

/// Ask for the key until it is a key or a skip. A key read from a pipe is taken as it is, so a
/// script can run `echo "$KEY" | jev-code key`.
fn ask(prompt: &str) -> std::io::Result<Answer> {
    if !std::io::stdin().is_terminal() {
        let mut line = String::new();
        std::io::stdin().read_line(&mut line)?;
        return Ok(Answer::parse(&line));
    }
    loop {
        eprint!("{prompt}");
        let _ = std::io::stderr().flush();
        let Some(typed) = read_hidden()? else { return Ok(Answer::Skip) };
        match Answer::parse(&typed) {
            Answer::Invalid(why) => eprintln!("that is not a key: {why}; try again, or press Enter to skip"),
            answer => return Ok(answer),
        }
    }
}

/// Save `key` and say where it went.
fn save(key: &str) -> Result<PathBuf, String> {
    let path = env_file::key_file().ok_or("cannot tell where the home folder is, so there is nowhere to save the key")?;
    env_file::save_setting(&path, KEY_NAME, key).map_err(|e| format!("could not save the key in {}: {e}", shown(&path)))?;
    std::env::set_var(KEY_NAME, key);
    Ok(path)
}

/// `jev-code key`: ask for the Jev key and save it in the key file, adding it or replacing the
/// one there.
pub fn key_command() -> i32 {
    let path = env_file::key_file();
    let place = path.as_deref().map(shown).unwrap_or_else(|| "the key file".into());
    if std::io::stdin().is_terminal() {
        let now = if key_is_set() { "A Jev key is set; a new one replaces it." } else { "No Jev key is set yet." };
        eprintln!("{now} It is optional: it lets Jev judge each task, instead of the local rules.");
    }
    match ask(&format!("Paste your Jev key (saved in {place}, not shown), or press Enter to leave it: ")) {
        Ok(Answer::Key(key)) => match save(&key) {
            Ok(path) => {
                println!("saved your Jev key in {}", shown(&path));
                0
            }
            Err(why) => {
                eprintln!("{why}");
                1
            }
        },
        Ok(Answer::Invalid(why)) => {
            eprintln!("not saved: that is not a key ({why})");
            2
        }
        Ok(Answer::Skip) => {
            eprintln!("left as it was");
            0
        }
        Err(e) => {
            eprintln!("could not read the key: {e}");
            1
        }
    }
}

/// On the first interactive start with no key and no key file, ask once for the key. Enter skips,
/// and the skip is remembered in the state folder, so the question never comes back;
/// `jev-code key` adds a key later.
pub fn first_start(interactive: bool) {
    let marker = marker();
    let file_exists = env_file::key_file().is_some_and(|p| std::fs::symlink_metadata(p).is_ok());
    let asked = marker.as_ref().is_some_and(|m| m.exists());
    let interactive = interactive && std::io::stdin().is_terminal() && std::io::stderr().is_terminal();
    if !should_ask(interactive, key_is_set(), file_exists, asked) {
        return;
    }
    let name = program_name();
    eprintln!("Welcome. A Jev key is optional: with one, Jev judges each task to pick the model; without one, local rules do.");
    let answer = ask("Paste your Jev key (not shown), or press Enter to skip: ");
    if let Some(m) = &marker {
        let _ = std::fs::write(m, b"");
    }
    match answer {
        Ok(Answer::Key(key)) => match save(&key) {
            Ok(path) => eprintln!("saved your Jev key in {}", shown(&path)),
            Err(why) => eprintln!("{why}; `{name} key` tries again"),
        },
        _ => eprintln!("skipped; `{name} key` adds one any time"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_a_skip_a_key_or_not_a_key() {
        assert_eq!(Answer::parse(""), Answer::Skip);
        assert_eq!(Answer::parse("  \n"), Answer::Skip);
        assert_eq!(Answer::parse("  ts_abc123=\n"), Answer::Key("ts_abc123=".into()));
        assert!(matches!(Answer::parse("two words"), Answer::Invalid(_)));
        assert!(matches!(Answer::parse("\"quoted\""), Answer::Invalid(_)));
        assert!(matches!(Answer::parse("a\u{1b}b"), Answer::Invalid(_)));
    }

    #[test]
    fn the_first_start_asks_only_once_and_only_when_nothing_is_set_up() {
        assert!(should_ask(true, false, false, false));
        assert!(!should_ask(false, false, false, false), "a script or the editor bridge is never asked");
        assert!(!should_ask(true, true, false, false), "a key in the environment is enough");
        assert!(!should_ask(true, false, true, false), "a key file means it is set up already");
        assert!(!should_ask(true, false, false, true), "a skip is remembered");
    }
}
