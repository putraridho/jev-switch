//! The folder's tree as the pane lists it: folders before files, by name, a folder's children
//! only while it is open; the files changed in this session above it; and Go to file, fuzzy on
//! the path with the changed files first.

use std::collections::BTreeSet;

/// A file or folder in the session's folder, by its path from the folder's root (`/` between
/// names on every platform).
#[derive(Clone, Debug, Eq, PartialEq, Hash, PartialOrd, Ord)]
pub struct Entry {
    /// Its path from the root, `src/screens/Chat.svelte`.
    pub path: String,
    /// Whether it is a folder.
    pub dir: bool,
}

impl Entry {
    /// A file at `path`.
    pub fn file(path: &str) -> Self {
        Self { path: path.to_owned(), dir: false }
    }

    /// A folder at `path`.
    pub fn dir(path: &str) -> Self {
        Self { path: path.to_owned(), dir: true }
    }

    /// Its last name.
    pub fn name(&self) -> &str {
        name_of(&self.path)
    }

    /// The folder it is in, `""` at the root.
    pub fn parent(&self) -> &str {
        parent_of(&self.path)
    }
}

/// The last name of a path.
pub fn name_of(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, name)| name)
}

/// The folder a path is in, `""` at the root.
pub fn parent_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(parent, _)| parent)
}

/// A file changed in this session, with its line counts.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Changed {
    /// Its path from the root.
    pub path: String,
    /// Lines added.
    pub added: u32,
    /// Lines removed.
    pub removed: u32,
}

/// One row of the tree on screen.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Row {
    /// The entry.
    pub entry: Entry,
    /// How deep it is (0 at the root).
    pub depth: usize,
    /// For a folder, whether it is open.
    pub open: bool,
    /// Whether it (or, for a folder, something in it) changed in this session.
    pub changed: bool,
}

/// The rows on screen: folders first, then files, each by name (case aside); a folder's
/// children follow it only while it is in `open`.
pub fn rows(entries: &[Entry], open: &BTreeSet<String>, changed: &[Changed]) -> Vec<Row> {
    let mut out = Vec::new();
    push_children("", 0, entries, open, changed, &mut out);
    out
}

fn push_children(parent: &str, depth: usize, entries: &[Entry], open: &BTreeSet<String>, changed: &[Changed], out: &mut Vec<Row>) {
    let mut children: Vec<&Entry> = entries.iter().filter(|e| e.parent() == parent).collect();
    children.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| a.name().to_lowercase().cmp(&b.name().to_lowercase())));
    for entry in children {
        let is_open = entry.dir && open.contains(&entry.path);
        let touched = changed.iter().any(|c| c.path == entry.path || (entry.dir && c.path.starts_with(&format!("{}/", entry.path))));
        out.push(Row { entry: entry.clone(), depth, open: is_open, changed: touched });
        if is_open {
            push_children(&entry.path, depth + 1, entries, open, changed, out);
        }
    }
}

/// The folders to open so `path` shows: each folder above it.
pub fn reveal(path: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut at = parent_of(path);
    while !at.is_empty() {
        out.push(at.to_owned());
        at = parent_of(at);
    }
    out.reverse();
    out
}

/// How well `query` matches `path`, or `None`: every character of the query in order (case
/// aside). Matches in the file's name, at the start of a name and in a run score higher.
pub fn score(query: &str, path: &str) -> Option<i32> {
    let query: Vec<char> = query.to_lowercase().chars().filter(|c| !c.is_whitespace()).collect();
    if query.is_empty() {
        return Some(0);
    }
    let lower: Vec<char> = path.to_lowercase().chars().collect();
    let name_from = lower.len() - name_of(path).chars().count();
    let mut at = 0;
    let mut total = 0;
    let mut last: Option<usize> = None;
    for wanted in query {
        let found = (at..lower.len()).find(|i| lower[*i] == wanted)?;
        let mut points = 1;
        if found >= name_from {
            points += 2;
        }
        if found == 0 || matches!(lower[found - 1], '/' | '.' | '_' | '-') {
            points += 3;
        }
        if last.is_some_and(|l| l + 1 == found) {
            points += 2;
        }
        total += points;
        last = Some(found);
        at = found + 1;
    }
    // Shorter paths win a tie.
    Some(total * 100 - lower.len() as i32)
}

/// Go to file: the files matching `query`, those changed in this session first, then by score.
/// At most `limit`.
pub fn find(query: &str, entries: &[Entry], changed: &[Changed], limit: usize) -> Vec<String> {
    let mut hits: Vec<(bool, i32, &str)> = entries
        .iter()
        .filter(|e| !e.dir)
        .filter_map(|e| score(query, &e.path).map(|s| (changed.iter().any(|c| c.path == e.path), s, e.path.as_str())))
        .collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then_with(|| a.2.cmp(b.2)));
    hits.into_iter().take(limit).map(|(_, _, path)| path.to_owned()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<Entry> {
        vec![
            Entry::file("README.md"),
            Entry::dir("src"),
            Entry::file("package.json"),
            Entry::dir("src/screens"),
            Entry::file("src/screens/Chat.svelte"),
            Entry::dir("src/screens/settings"),
            Entry::file("src/screens/settings/Appearance.svelte"),
            Entry::file("src/screens/settings/keyboard.svelte"),
            Entry::dir("tests"),
        ]
    }

    #[test]
    fn folders_come_first_and_children_show_only_when_open() {
        let changed = vec![Changed { path: "src/screens/settings/Appearance.svelte".into(), added: 24, removed: 9 }];
        let closed = rows(&sample(), &BTreeSet::new(), &changed);
        let names: Vec<&str> = closed.iter().map(|r| r.entry.name()).collect();
        assert_eq!(names, ["src", "tests", "package.json", "README.md"]);
        assert!(closed[0].changed);
        assert!(!closed[1].changed);
        let open: BTreeSet<String> = reveal("src/screens/settings/Appearance.svelte").into_iter().collect();
        let all = rows(&sample(), &open, &changed);
        let shown: Vec<(&str, usize)> = all.iter().map(|r| (r.entry.name(), r.depth)).collect();
        assert_eq!(&shown[..5], &[("src", 0), ("screens", 1), ("settings", 2), ("Appearance.svelte", 3), ("keyboard.svelte", 3)]);
        assert_eq!(shown[5], ("Chat.svelte", 2));
    }

    #[test]
    fn go_to_file_puts_changed_files_first_then_the_best_match() {
        let changed = vec![Changed { path: "src/screens/settings/Appearance.svelte".into(), added: 1, removed: 0 }];
        assert_eq!(find("svelte", &sample(), &changed, 10)[0], "src/screens/settings/Appearance.svelte");
        assert_eq!(find("chat", &sample(), &[], 10), ["src/screens/Chat.svelte"]);
        assert_eq!(find("kbd", &sample(), &[], 10), ["src/screens/settings/keyboard.svelte"]);
        assert!(find("zzz", &sample(), &[], 10).is_empty());
        assert_eq!(find("", &sample(), &[], 2).len(), 2);
        assert!(score("readme", "README.md") > score("readme", "docs/r/e/a/d/m/e.txt"));
    }
}
