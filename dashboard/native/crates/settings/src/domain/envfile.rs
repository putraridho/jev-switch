//! Editing the text of `~/.jev-router.env`: setting one variable and reading one back, over
//! strings. Every other line (comments, other keys, `export` prefixes) is kept as it is.
//! The file's IO and permissions are the adapter's; nothing here touches the disk.

/// Why a pasted key can't be saved.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyProblem {
    /// Nothing was typed.
    Empty,
    /// It has a space or a line break inside, so it was not copied whole.
    NotWhole,
}

impl KeyProblem {
    /// The sentence under the field.
    pub fn words(self) -> &'static str {
        match self {
            Self::Empty => "Paste the key first.",
            Self::NotWhole => "A key has no spaces or line breaks. Check it was copied whole.",
        }
    }
}

/// The key as it will be saved: the pasted text without the whitespace around it.
pub fn clean_key(raw: &str) -> Result<String, KeyProblem> {
    let key = raw.trim();
    if key.is_empty() {
        Err(KeyProblem::Empty)
    } else if key.chars().any(char::is_whitespace) {
        Err(KeyProblem::NotWhole)
    } else {
        Ok(key.to_owned())
    }
}

/// The name a line sets, if it is an assignment (`NAME=value` or `export NAME=value`).
fn assigned(line: &str) -> Option<&str> {
    let line = line.trim();
    let line = line.strip_prefix("export ").map_or(line, str::trim_start);
    line.split_once('=').map(|(name, _)| name.trim()).filter(|name| !name.is_empty() && !name.starts_with('#'))
}

/// `text` with `name` set to `value`: the first line that sets it is replaced (keeping its
/// `export`), later lines that set it are dropped, and a missing one is added at the end.
/// The text ends with a line break.
pub fn set(text: &str, name: &str, value: &str) -> String {
    let mut out = String::with_capacity(text.len() + name.len() + value.len() + 2);
    let mut done = false;
    for line in text.lines() {
        if assigned(line) == Some(name) {
            if !done {
                done = true;
                if line.trim_start().starts_with("export ") {
                    out.push_str("export ");
                }
                out.push_str(&format!("{name}={value}\n"));
            }
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    if !done {
        out.push_str(&format!("{name}={value}\n"));
    }
    out
}

/// `text` without any line that sets `name`.
pub fn unset(text: &str, name: &str) -> String {
    text.lines().filter(|line| assigned(line) != Some(name)).fold(String::with_capacity(text.len()), |mut out, line| {
        out.push_str(line);
        out.push('\n');
        out
    })
}

/// The value `text` gives `name` (the first line that sets it), without one layer of quotes.
pub fn get(text: &str, name: &str) -> Option<String> {
    text.lines().find(|line| assigned(line) == Some(name)).and_then(|line| {
        let (_, value) = line.split_once('=')?;
        Some(value.trim().trim_matches(|c| c == '"' || c == '\'').to_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "# keys\nJEV_API_KEY=abc\nexport DEEPSEEK_API_KEY=old\n\nOTHER=1\n";

    #[test]
    fn replaces_the_line_and_keeps_the_rest() {
        let out = set(FILE, "DEEPSEEK_API_KEY", "new");
        assert_eq!(out, "# keys\nJEV_API_KEY=abc\nexport DEEPSEEK_API_KEY=new\n\nOTHER=1\n");
    }

    #[test]
    fn adds_a_missing_variable_at_the_end() {
        assert_eq!(set("A=1", "B", "2"), "A=1\nB=2\n");
        assert_eq!(set("", "B", "2"), "B=2\n");
        assert_eq!(set("A=1\n", "B", "2"), "A=1\nB=2\n");
    }

    #[test]
    fn a_name_that_is_a_prefix_of_another_is_left_alone() {
        let out = set("DEEPSEEK_API_KEY_2=x\n", "DEEPSEEK_API_KEY", "k");
        assert_eq!(out, "DEEPSEEK_API_KEY_2=x\nDEEPSEEK_API_KEY=k\n");
    }

    #[test]
    fn drops_repeats_and_ignores_comments() {
        let out = set("K=1\n# K=2\nK=3\n", "K", "9");
        assert_eq!(out, "K=9\n# K=2\n");
        assert_eq!(unset("K=1\nA=2\nexport K=3\n", "K"), "A=2\n");
    }

    #[test]
    fn reads_a_value_back() {
        assert_eq!(get(FILE, "DEEPSEEK_API_KEY").as_deref(), Some("old"));
        assert_eq!(get("K=\"q\"\n", "K").as_deref(), Some("q"));
        assert_eq!(get(FILE, "NOPE"), None);
    }

    #[test]
    fn a_pasted_key_is_trimmed_and_must_be_whole() {
        assert_eq!(clean_key("  sk-abc\n").as_deref(), Ok("sk-abc"));
        assert_eq!(clean_key("   "), Err(KeyProblem::Empty));
        assert_eq!(clean_key("sk abc"), Err(KeyProblem::NotWhole));
    }
}
