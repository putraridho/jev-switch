//! The session's folder on disk. The listing honours `.gitignore` (through `git ls-files`, or a
//! walk that skips the usual build folders when the folder isn't a repository); what changed in
//! the session is the Changes sheet's own reading (everything the branch changed against its
//! base, with what isn't committed). Writes go to a file beside the target and are renamed over
//! it, so a failed write leaves the file as it was. Every call blocks; callers run it off the UI
//! thread.

use std::collections::hash_map::DefaultHasher;
use std::collections::BTreeSet;
use std::hash::{Hash, Hasher};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::UNIX_EPOCH;

use changes::application::ports::ReadChanges;
use changes::domain::diff::{FileChange, FileDiff};
use changes::domain::scope::Scope;

use crate::application::ports::{FolderError, Files, Listing, Loaded};
use crate::domain::kind::{is_text, MAX_BYTES};
use crate::domain::tree::{parent_of, Changed, Entry};

/// The most entries listed: past it the tree shows the first ones.
pub const MAX_ENTRIES: usize = 20_000;
/// Folders a walk skips when there is no `.gitignore` to ask.
const SKIP: [&str; 8] = [".git", "node_modules", "target", "dist", "build", ".venv", "__pycache__", ".next"];

/// A folder on disk.
pub struct DiskFolder {
    root: PathBuf,
    worktree: bool,
    git: Arc<dyn ReadChanges>,
    /// The files last listed, whose times the stamp reads.
    listed: Mutex<Vec<String>>,
    /// The last reading of the session's changes, by the stamp it was read at.
    changes: Mutex<Option<(u64, Vec<FileDiff>)>>,
}

impl DiskFolder {
    /// The folder at `root`; `worktree` when it is the session's worktree; `git` reads what
    /// changed in it.
    pub fn new(root: PathBuf, worktree: bool, git: Arc<dyn ReadChanges>) -> Self {
        Self { root, worktree, git, listed: Mutex::new(Vec::new()), changes: Mutex::new(None) }
    }

    /// `path` under the root, refused when it would leave it: by `..` or an absolute path, or
    /// through a symbolic link (the file, or a folder above it) that points outside the root.
    fn inside(&self, path: &str) -> Result<PathBuf, FolderError> {
        let outside = || FolderError::Failed(format!("{path} is outside the session's folder"));
        let relative = Path::new(path);
        let safe = relative.components().all(|c| matches!(c, Component::Normal(_)));
        if !safe || path.is_empty() {
            return Err(outside());
        }
        let root = self.root.canonicalize().map_err(|_| FolderError::Gone)?;
        let full = self.root.join(relative);
        // The file when it is there (a link is followed), else the folder it would be written in.
        let real = match full.canonicalize() {
            Ok(real) => real,
            Err(_) => {
                let parent = full.parent().ok_or_else(outside)?.canonicalize().map_err(|_| FolderError::Gone)?;
                parent.join(full.file_name().ok_or_else(outside)?)
            }
        };
        if real.starts_with(&root) {
            Ok(real)
        } else {
            Err(outside())
        }
    }

    fn git_files(&self) -> Option<Vec<String>> {
        let output = Command::new("git")
            .arg("-C")
            .arg(&self.root)
            .args(["-c", "core.quotepath=off", "ls-files", "-z", "--cached", "--others", "--exclude-standard"])
            .env("GIT_OPTIONAL_LOCKS", "0")
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()
            .filter(|out| out.status.success())?;
        let text = String::from_utf8_lossy(&output.stdout);
        let root = &self.root;
        // Files in the index but deleted in the folder stay out.
        Some(text.split('\0').filter(|p| !p.is_empty() && root.join(p).exists()).take(MAX_ENTRIES).map(str::to_owned).collect())
    }

    fn walk(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut stack = vec![PathBuf::new()];
        while let Some(dir) = stack.pop() {
            let Ok(read) = std::fs::read_dir(self.root.join(&dir)) else { continue };
            for item in read.flatten() {
                let name = item.file_name().to_string_lossy().into_owned();
                let path = dir.join(&name);
                match item.file_type() {
                    Ok(kind) if kind.is_dir() => {
                        if !SKIP.contains(&name.as_str()) && !name.starts_with('.') {
                            stack.push(path);
                        }
                    }
                    Ok(_) => out.push(path.to_string_lossy().replace('\\', "/")),
                    Err(_) => {}
                }
                if out.len() >= MAX_ENTRIES {
                    return out;
                }
            }
        }
        out
    }

    /// The session's changed files, read again only when the folder changed.
    fn diffs(&self) -> Vec<FileDiff> {
        let stamp = self.stamp();
        if let Some((at, diffs)) = self.changes.lock().ok().and_then(|c| c.clone()) {
            if at == stamp {
                return diffs;
            }
        }
        let diffs: Vec<FileDiff> = self.git.changes(&self.root, &Scope::Everything).map(|set| set.files().map(|(_, file)| file.clone()).collect()).unwrap_or_default();
        if let Ok(mut cache) = self.changes.lock() {
            *cache = Some((stamp, diffs.clone()));
        }
        diffs
    }
}

/// Every folder above each file.
fn with_folders(files: Vec<String>) -> Vec<Entry> {
    let mut dirs = BTreeSet::new();
    for file in &files {
        let mut at = parent_of(file);
        while !at.is_empty() && dirs.insert(at.to_owned()) {
            at = parent_of(at);
        }
    }
    dirs.into_iter().map(|d| Entry::dir(&d)).chain(files.into_iter().map(|f| Entry::file(&f))).collect()
}

/// Whether a file carries the executable bit (never on Windows, where the extension decides).
fn is_executable(meta: &std::fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.is_file() && meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        false
    }
}

fn mtime(path: &Path) -> u128 {
    std::fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos())
}

impl Listing for DiskFolder {
    fn name(&self) -> String {
        self.root.file_name().map_or_else(|| self.root.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned())
    }

    fn is_worktree(&self) -> bool {
        self.worktree
    }

    fn entries(&self) -> Result<Vec<Entry>, FolderError> {
        if !self.root.is_dir() {
            return Err(FolderError::Gone);
        }
        let mut files = self.git_files().unwrap_or_else(|| self.walk());
        files.sort();
        if let Ok(mut listed) = self.listed.lock() {
            listed.clone_from(&files);
        }
        Ok(with_folders(files))
    }

    fn changed(&self) -> Vec<Changed> {
        self.diffs().into_iter().filter(|d| d.change != FileChange::Deleted).map(|d| Changed { path: d.path, added: d.added, removed: d.removed }).collect()
    }

    fn changed_lines(&self, path: &str) -> BTreeSet<usize> {
        self.diffs()
            .iter()
            .find(|d| d.path == path)
            .map(|d| d.hunks.iter().flat_map(|h| h.lines.iter()).filter(|l| l.kind == changes::domain::diff::LineKind::Added).filter_map(|l| l.new).map(|n| n.saturating_sub(1) as usize).collect())
            .unwrap_or_default()
    }

    fn stamp(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        mtime(&self.root).hash(&mut hasher);
        if let Some(git_dir) = git_dir_of(&self.root) {
            mtime(&git_dir.join("HEAD")).hash(&mut hasher);
            mtime(&git_dir.join("index")).hash(&mut hasher);
            mtime(&git_dir.join("logs").join("HEAD")).hash(&mut hasher);
        }
        if let Ok(listed) = self.listed.lock() {
            for file in listed.iter() {
                mtime(&self.root.join(file)).hash(&mut hasher);
                // A file whose parent folder gained or lost an entry.
                mtime(&self.root.join(parent_of(file))).hash(&mut hasher);
            }
        }
        hasher.finish()
    }
}

/// Resolves the `.git` directory for `root` (following a worktree's `.git` gitdir pointer file).
fn git_dir_of(root: &Path) -> Option<PathBuf> {
    let dot_git = root.join(".git");
    if dot_git.is_dir() {
        return Some(dot_git);
    }
    let text = std::fs::read_to_string(&dot_git).ok()?;
    let target = text.lines().next()?.strip_prefix("gitdir:")?.trim();
    let path = PathBuf::from(target);
    Some(if path.is_absolute() { path } else { root.join(path) })
}

impl Files for DiskFolder {
    fn read(&self, path: &str) -> Result<Loaded, FolderError> {
        let full = self.inside(path)?;
        let file = std::fs::File::open(&full).map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { FolderError::Gone } else { FolderError::Failed(e.to_string()) })?;
        let meta = file.metadata().ok();
        let bytes = meta.as_ref().map_or(0, std::fs::Metadata::len);
        let executable = meta.as_ref().is_some_and(is_executable);
        let mut head = Vec::new();
        file.take(MAX_BYTES + 1).read_to_end(&mut head).map_err(|e| FolderError::Failed(e.to_string()))?;
        // Cut a too-big file at a character boundary so the start still reads as text.
        if head.len() as u64 > MAX_BYTES {
            head.truncate(MAX_BYTES as usize);
            while !head.is_empty() && std::str::from_utf8(&head).is_err() {
                head.pop();
            }
        }
        if !is_text(&head) {
            return Ok(Loaded { bytes, text: None, lines: 0, executable });
        }
        let text = String::from_utf8(head).unwrap_or_default();
        let lines = text.lines().count();
        Ok(Loaded { bytes, text: Some(text), lines, executable })
    }

    fn write(&self, path: &str, text: &str) -> Result<(), FolderError> {
        let full = self.inside(path)?;
        let name = full.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let temp = full.with_file_name(format!(".{name}.flashboard-save"));
        std::fs::write(&temp, text).map_err(|e| FolderError::Failed(e.to_string()))?;
        if let Ok(meta) = std::fs::metadata(&full) {
            let _ = std::fs::set_permissions(&temp, meta.permissions());
        }
        std::fs::rename(&temp, &full).map_err(|e| {
            let _ = std::fs::remove_file(&temp);
            FolderError::Failed(e.to_string())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use changes::application::ports::{GitError, History};
    use changes::domain::changes::ChangeSet;

    struct NoGit;

    impl ReadChanges for NoGit {
        fn history(&self, _: &Path) -> Result<History, GitError> {
            Err(GitError::NotARepository)
        }

        fn changes(&self, _: &Path, _: &Scope) -> Result<ChangeSet, GitError> {
            Ok(ChangeSet::default())
        }

        fn compare_url(&self, _: &Path) -> Option<String> {
            None
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("flashboard-sidepane-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src/node_modules")).unwrap();
        std::fs::write(dir.join("src/a.txt"), "one\ntwo\n").unwrap();
        std::fs::write(dir.join("src/node_modules/x.js"), "x").unwrap();
        std::fs::write(dir.join("pic.bin"), [0u8, 1, 2]).unwrap();
        dir
    }

    #[test]
    fn a_folder_lists_reads_and_writes_inside_itself_only() {
        let dir = scratch("disk");
        let folder = DiskFolder::new(dir.clone(), false, Arc::new(NoGit));
        let entries = folder.entries().unwrap();
        assert!(entries.contains(&Entry::dir("src")));
        assert!(entries.contains(&Entry::file("src/a.txt")));
        assert!(!entries.iter().any(|e| e.path.contains("node_modules")));
        let loaded = folder.read("src/a.txt").unwrap();
        assert_eq!((loaded.text.as_deref(), loaded.lines), (Some("one\ntwo\n"), 2));
        assert_eq!(folder.read("pic.bin").unwrap().text, None);
        assert_eq!(folder.read("gone.txt"), Err(FolderError::Gone));
        let before = folder.stamp();
        folder.write("src/a.txt", "uno\n").unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("src/a.txt")).unwrap(), "uno\n");
        assert!(!dir.join("src/.a.txt.flashboard-save").exists());
        assert!(folder.write("../escape.txt", "x").is_err());
        assert!(folder.read("/etc/passwd").is_err());
        #[cfg(unix)]
        {
            let outside = std::env::temp_dir().join(format!("flashboard-sidepane-outside-{}", std::process::id()));
            std::fs::create_dir_all(&outside).unwrap();
            std::fs::write(outside.join("secret.txt"), "no").unwrap();
            std::os::unix::fs::symlink(outside.join("secret.txt"), dir.join("notes")).unwrap();
            std::os::unix::fs::symlink(&outside, dir.join("away")).unwrap();
            assert!(folder.read("notes").is_err(), "a link to a file outside is refused");
            assert!(folder.read("away/secret.txt").is_err(), "a link to a folder outside is refused");
            assert!(folder.write("away/new.txt", "x").is_err(), "nothing is written through it");
            assert!(!outside.join("new.txt").exists());
            std::os::unix::fs::symlink(dir.join("src/a.txt"), dir.join("inner")).unwrap();
            assert!(folder.read("inner").is_ok(), "a link inside the folder still reads");
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dir.join("pic.bin"), std::fs::Permissions::from_mode(0o755)).unwrap();
            assert!(folder.read("pic.bin").unwrap().executable);
            let _ = std::fs::remove_dir_all(outside);
        }
        let _ = before;
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn git_metadata_changes_move_the_stamp() {
        let dir = scratch("disk-git-stamp");
        let git_dir = dir.join(".git");
        std::fs::create_dir_all(git_dir.join("logs")).unwrap();
        std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        std::fs::write(git_dir.join("index"), b"v1").unwrap();
        let folder = DiskFolder::new(dir.clone(), false, Arc::new(NoGit));
        let _ = folder.entries();
        let before = folder.stamp();
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(git_dir.join("index"), b"v2-changed").unwrap();
        let after = folder.stamp();
        assert_ne!(before, after, "staging or committing changes .git/index and must move the stamp");
        assert_eq!(git_dir_of(&dir), Some(git_dir));
        let _ = std::fs::remove_dir_all(dir);
    }
}
