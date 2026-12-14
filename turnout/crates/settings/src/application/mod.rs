//! Pure changelog release parser for `Settings › What's new`.

use crate::domain::ReleaseEntry;

/// Parses `## X.Y.Z` release sections (skipping `## Unreleased`) and top-level `- ...` bullets from
/// `CHANGELOG.md` markdown, tagging `current_version` with `"You're on this one"`.
pub fn parse_changelog_releases(markdown: &str, current_version: &str, max_releases: usize) -> Vec<ReleaseEntry> {
    let mut out: Vec<ReleaseEntry> = Vec::new();
    let mut current: Option<ReleaseEntry> = None;

    for raw_line in markdown.lines() {
        let trimmed = raw_line.trim();
        if let Some(rest) = trimmed.strip_prefix("## ") {
            if let Some(fin) = current.take() {
                if !fin.lines.is_empty() {
                    out.push(fin);
                    if out.len() >= max_releases {
                        return out;
                    }
                }
            }
            let version = rest.split_whitespace().next().unwrap_or("").trim_start_matches('v');
            if version.is_empty() || version.eq_ignore_ascii_case("unreleased") {
                continue;
            }
            let meta = if version == current_version {
                "You're on this one".to_owned()
            } else {
                String::new()
            };
            current = Some(ReleaseEntry { version: version.to_owned(), meta, lines: Vec::new() });
            continue;
        }
        if let Some(bullet) = raw_line.strip_prefix("- ") {
            if let Some(entry) = &mut current {
                if entry.lines.len() < 4 {
                    entry.lines.push(bullet.trim().to_owned());
                }
            }
        }
    }
    if let Some(fin) = current {
        if !fin.lines.is_empty() && out.len() < max_releases {
            out.push(fin);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_numbered_releases_and_marks_current_version() {
        let md = "# Changelog\n\n## Unreleased\n- Draft item\n\n## 1.52.1\n- Fixed pasting.\n\n## 1.52.0\n- Added routing.\n";
        let got = parse_changelog_releases(md, "1.52.1", 3);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].version, "1.52.1");
        assert_eq!(got[0].meta, "You're on this one");
        assert_eq!(got[0].lines, vec!["Fixed pasting."]);
        assert_eq!(got[1].version, "1.52.0");
    }
}
