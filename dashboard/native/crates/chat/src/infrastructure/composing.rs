//! The composer's adapters over the real machine: the files of the working folder (walked off
//! the UI thread, capped), the commands the app runs and the folder's skills, and the sessions
//! an @ can point at. The design's samples are in `composing_sample`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use jev_chat_core::workspace::{SkillScope, SkillView};
use jev_chat_io::workspace::skills_list;

use crate::application::composing::{Commands, Files, References};
use crate::application::ports::{Sessions, WorkingFolder};
use crate::domain::mentions::{self, Item, Reference, Source};
use crate::domain::sessions::Session;

/// The most files and folders a walk lists.
pub const MAX_ENTRIES: usize = 20_000;
/// The deepest folder a walk goes into.
pub const MAX_DEPTH: usize = 10;
/// Folders a walk never goes into: version control, build output, dependencies.
const SKIPPED: [&str; 8] = ["node_modules", "target", "dist", "build", "out", "vendor", "__pycache__", "venv"];
/// Extensions of files that are not text, which an @ does not offer.
const BINARY: [&str; 24] = [
    "png", "jpg", "jpeg", "gif", "webp", "ico", "pdf", "zip", "gz", "tgz", "xz", "7z", "woff", "woff2", "ttf", "otf", "mp3", "mp4", "mov", "so", "dylib", "exe", "o", "class",
];

/// Walks a folder on disk.
#[derive(Clone, Copy, Debug, Default)]
pub struct DiskFiles;

impl Files for DiskFiles {
    fn walk(&self, root: PathBuf) -> Vec<Reference> {
        walk(&root, MAX_ENTRIES, MAX_DEPTH)
    }
}

/// The text files below `root` and the folders holding them, at most `cap` entries and `depth`
/// folders deep, breadth first so the top of the tree is never the part that is cut. Hidden
/// names, [`SKIPPED`] folders and binary files are left out. Each file's tokens come from its
/// size; each folder's are its files' together.
fn walk(root: &Path, cap: usize, depth: usize) -> Vec<Reference> {
    let mut files: Vec<(String, u64)> = Vec::new();
    let mut queue = std::collections::VecDeque::from([(PathBuf::new(), 0usize)]);
    'walk: while let Some((dir, level)) = queue.pop_front() {
        let Ok(entries) = std::fs::read_dir(root.join(&dir)) else { continue };
        let mut names: Vec<_> = entries.filter_map(Result::ok).collect();
        names.sort_by_key(std::fs::DirEntry::file_name);
        for entry in names {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let Ok(kind) = entry.file_type() else { continue };
            let relative = dir.join(&name);
            if kind.is_dir() {
                if level < depth && !SKIPPED.contains(&name.as_str()) {
                    queue.push_back((relative, level + 1));
                }
            } else if kind.is_file() && !is_binary(&name) {
                let bytes = entry.metadata().map_or(0, |m| m.len());
                files.push((relative.to_string_lossy().replace('\\', "/"), bytes));
                if files.len() >= cap {
                    break 'walk;
                }
            }
        }
    }
    let mut folders: HashMap<String, (u32, u64)> = HashMap::new();
    for (path, bytes) in &files {
        let mut at = path.as_str();
        while let Some(cut) = at.rfind('/') {
            at = &path[..cut];
            let held = folders.entry(format!("{at}/")).or_default();
            held.0 += 1;
            held.1 += bytes;
        }
    }
    let mut found: Vec<Reference> = files.iter().map(|(path, bytes)| Reference::file(path, Some(mentions::estimate(*bytes)), false)).collect();
    found.extend(folders.into_iter().map(|(path, (count, bytes))| Reference::folder(&path, count, Some(mentions::estimate(bytes)))));
    found.truncate(cap);
    found
}

fn is_binary(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, ext)| BINARY.iter().any(|b| ext.eq_ignore_ascii_case(b)))
}

/// The app's own commands and the working folder's skills. The skills are read on a thread of
/// their own the first time a folder is asked for, and again when it changes; until they
/// arrive the app's commands are all there is.
pub struct SkillCommands {
    folder: Rc<dyn WorkingFolder>,
    read: Arc<Mutex<Read>>,
}

/// The skills last read, and for which folder.
#[derive(Default)]
struct Read {
    folder: Option<PathBuf>,
    skills: Arc<[Item]>,
    reading: bool,
}

impl SkillCommands {
    /// Commands over `folder`.
    pub fn new(folder: Rc<dyn WorkingFolder>) -> Self {
        Self { folder, read: Arc::default() }
    }
}

impl Commands for SkillCommands {
    fn items(&self) -> Arc<[Item]> {
        let folder = self.folder.path();
        let skills = {
            let Ok(mut read) = self.read.lock() else { return mentions::app_commands().into() };
            if read.folder.as_ref() != Some(&folder) && !read.reading {
                read.reading = true;
                let shared = Arc::clone(&self.read);
                let target = folder.clone();
                std::thread::spawn(move || {
                    let skills: Arc<[Item]> = skills_list(&target).skills.iter().map(skill).collect();
                    if let Ok(mut read) = shared.lock() {
                        *read = Read { folder: Some(target), skills, reading: false };
                    }
                });
            }
            Arc::clone(&read.skills)
        };
        mentions::app_commands().into_iter().chain(skills.iter().cloned()).collect()
    }
}

/// A skill as the menu lists it: its description, where it comes from, what it adds (its
/// `SKILL.md`'s size), and hatched when it is turned off.
fn skill(view: &SkillView) -> Item {
    let source = match view.scope {
        SkillScope::Project => Source::Project,
        SkillScope::User => Source::Personal,
        SkillScope::Plugin => Source::Plugin,
    };
    let tokens = std::fs::metadata(&view.path).map_or(0, |m| mentions::estimate(m.len()));
    let item = Item::skill(&format!("/{}", view.name), &view.description, source, tokens);
    if view.enabled {
        item
    } else {
        item.unavailable("Turned off", "Settings")
    }
}

/// The past sessions an @ can point at. Their summaries' sizes are not known, so they carry no
/// token count.
pub struct SessionReferences {
    sessions: Rc<dyn Sessions>,
}

impl SessionReferences {
    /// References over `sessions`.
    pub fn new(sessions: Rc<dyn Sessions>) -> Self {
        Self { sessions }
    }
}

impl References for SessionReferences {
    fn references(&self) -> Vec<Reference> {
        let today = self.sessions.today();
        let mut sessions: Vec<Session> = self.sessions.list().into_iter().filter(|s| !s.archived).collect();
        sessions.sort_by_key(|s| std::cmp::Reverse(s.last_active));
        sessions
            .iter()
            .take(40)
            .map(|s| {
                let title = s.title.as_deref().unwrap_or(&s.first_message);
                let provider = s.providers.first().map_or("", |p| &**p);
                Reference::session(title, provider, &ago(today - s.last_active), None)
            })
            .collect()
    }
}

/// "today", "yesterday", "3 days ago".
fn ago(days: i64) -> String {
    match days {
        ..=0 => "today".to_owned(),
        1 => "yesterday".to_owned(),
        n => format!("{n} days ago"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::mentions::ItemKind;

    #[test]
    fn a_walk_lists_text_files_and_their_folders_with_tokens() {
        let dir = jev_testkit_free_dir();
        std::fs::create_dir_all(dir.join("src/inner")).expect("dirs");
        std::fs::create_dir_all(dir.join("target")).expect("dirs");
        std::fs::create_dir_all(dir.join(".git")).expect("dirs");
        std::fs::write(dir.join("README.md"), "x".repeat(400)).expect("file");
        std::fs::write(dir.join("src/a.rs"), "x".repeat(800)).expect("file");
        std::fs::write(dir.join("src/inner/b.rs"), "x".repeat(1_200)).expect("file");
        std::fs::write(dir.join("src/logo.png"), "x").expect("file");
        std::fs::write(dir.join("target/skip.rs"), "x").expect("file");
        std::fs::write(dir.join(".git/config"), "x").expect("file");
        let found = walk(&dir, 100, 10);
        let label = |r: &Reference| r.label.to_string();
        let mut names: Vec<String> = found.iter().map(label).collect();
        names.sort();
        assert_eq!(names, ["README.md", "src/", "src/a.rs", "src/inner/", "src/inner/b.rs"]);
        let src = found.iter().find(|r| &*r.label == "src/").expect("src");
        assert_eq!(src.tokens, Some(500));
        assert_eq!(src.note(), "folder · 2 files");
        assert!(walk(&dir, 2, 10).len() <= 2);
        assert!(walk(&dir.join("missing"), 10, 10).is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    fn jev_testkit_free_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("flashboard-walk-{}-{:?}", std::process::id(), std::thread::current().id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn days_ago_reads_as_words() {
        assert_eq!(ago(0), "today");
        assert_eq!(ago(1), "yesterday");
        assert_eq!(ago(2), "2 days ago");
    }

    #[test]
    fn a_skill_names_where_it_comes_from_and_a_turned_off_one_is_hatched() {
        let view = |enabled| SkillView { name: "release".into(), description: "Walk".into(), scope: SkillScope::User, plugin: None, enabled, path: "/nonexistent/SKILL.md".into(), problem: None };
        let on = skill(&view(true));
        assert_eq!(&*on.name, "/release");
        assert!(matches!(on.kind, ItemKind::Skill { source: Source::Personal, tokens: 0 }));
        assert!(on.unavailable.is_none());
        assert!(skill(&view(false)).unavailable.is_some());
    }
}
