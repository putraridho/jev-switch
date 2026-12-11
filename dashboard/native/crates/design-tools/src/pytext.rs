//! Python's text conventions the saved results and frame lists were written against.

use std::path::{Path, PathBuf};

/// Python's `str.isspace` for one character (Unicode white space plus the ASCII separators U+001C to U+001F).
pub fn is_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// Python's `str.strip()`.
pub fn strip(s: &str) -> &str {
    s.trim_matches(is_space)
}

/// Python's `str.rstrip()`.
pub fn rstrip(s: &str) -> &str {
    s.trim_end_matches(is_space)
}

/// A text file as Python's `open(path, encoding="utf-8").read()` returns it: `\r\n` and `\r` become `\n`.
pub fn read_text(path: &Path) -> Result<String, Box<dyn std::error::Error>> {
    let raw = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(raw.replace("\r\n", "\n").replace('\r', "\n"))
}

/// Python's `sorted(Path(dir).glob("*.<ext>"))`: files by name, hidden names left out.
pub fn glob_ext(dir: &Path, ext: &str) -> Result<Vec<PathBuf>, Box<dyn std::error::Error>> {
    let suffix = format!(".{ext}");
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let entry = entry?;
        let name = entry.file_name();
        if let Some(name) = name.to_str() {
            if !name.starts_with('.') && name.ends_with(&suffix) {
                found.push(entry.path());
            }
        }
    }
    found.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    Ok(found)
}

/// The text before the last `.` of a file name (Python's `Path.stem`).
pub fn stem(path: &Path) -> String {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    match name.rfind('.') {
        Some(i) if i > 0 => name[..i].to_string(),
        _ => name.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_follows_python_whitespace() {
        assert_eq!(strip("\u{1c} a b \u{a0}\n"), "a b");
        assert_eq!(rstrip("x \u{1f}\n"), "x");
    }

    #[test]
    fn stem_drops_the_last_extension_only() {
        assert_eq!(stem(Path::new("d/01-a.b.png")), "01-a.b");
        assert_eq!(stem(Path::new(".png")), ".png");
    }

    #[test]
    fn glob_lists_sorted_visible_matches() {
        let dir = std::env::temp_dir().join(format!("fb-glob-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for n in ["b.png", "a.png", ".h.png", "c.txt"] {
            std::fs::write(dir.join(n), "").unwrap();
        }
        let names: Vec<_> = glob_ext(&dir, "png").unwrap().iter().map(|p| stem(p)).collect();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(names, ["a", "b"]);
    }
}
