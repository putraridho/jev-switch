//! Files going with a chat message: what may be attached, how pasted content is kept, and how
//! the attachments are handed to the engine.
//!
//! Every attachment ends up as a file on disk. Pictures go to the model as images (the engine
//! takes their paths); anything else (text, code, PDFs, video, archives, folders) is listed by
//! path in the prompt for the model to open. Any file may be attached, whatever its kind or
//! size: pasted content is written to a private staging folder first, and a file that is sent
//! as a path (over [`MAX_BYTES`], not readable into the message, or a folder) is copied into
//! the session's own folder by [`keep_for_session`].

use jev_chat_core::ipc::{ChatAttachResult, ChatAttachment, ChatAttachmentKind};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// The largest file read into the message, in bytes (20 MB). Bigger files are sent as a path.
pub const MAX_BYTES: u64 = 20 * 1024 * 1024;

/// The most attachments one message can carry.
pub const MAX_PER_MESSAGE: usize = 10;

/// How long staged (pasted) files are kept before a later paste clears them.
const STAGE_KEEP: Duration = Duration::from_hours(7 * 24);

/// Extensions sent as images.
const IMAGE_EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "gif", "webp"];

/// The prompt used when a message is only attachments.
const ONLY_ATTACHMENTS: &str = "See the attached files.";

/// The line that heads the files listed for the model to read.
const FILES_HEADING: &str = "Attached files (read them at these paths):";

/// The name a pasted text goes by.
const PASTED_NAME: &str = "Pasted text";

/// What marks a pasted text in that list.
const PASTED_NOTE: &str = " (pasted text)";

/// Checks the file at `path` and describes it as an attachment, or says why it can't be one.
/// A staged pasted-text file keeps its `"Pasted text"` name, text kind and line count.
pub fn check_path(path: &Path) -> ChatAttachResult {
    if is_staged_pasted_text(path) {
        check(path, String::from(PASTED_NAME), true)
    } else {
        check(path, display_name(path), false)
    }
}

/// Writes pasted or uploaded bytes under `dir` as `name` and checks the result. Old staged
/// files are cleared on the way.
pub fn stage_bytes(dir: &Path, name: &str, bytes: &[u8], now: SystemTime) -> ChatAttachResult {
    let shown = safe_name(name);
    let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    match write_staged(dir, &shown, bytes, now) {
        Some(path) => check(&path, shown, false),
        None => refused(&shown, Some(size), "couldn't keep the file"),
    }
}

/// Writes pasted or uploaded bytes (`data`, base64) under `dir` as `name` and checks the
/// result. Old staged files are cleared on the way.
pub fn stage_data(dir: &Path, name: &str, data: &str, now: SystemTime) -> ChatAttachResult {
    let shown = safe_name(name);
    let Some(bytes) = decode_base64(data) else {
        return refused(&shown, None, "couldn't read the file");
    };
    stage_bytes(dir, &shown, &bytes, now)
}

/// Keeps pasted `text` under `dir` as a numbered text file and describes it.
pub fn stage_text(dir: &Path, text: &str, now: SystemTime) -> ChatAttachResult {
    let stamp = now
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let name = format!("pasted-text-{stamp}.txt");
    let size = u64::try_from(text.len()).unwrap_or(u64::MAX);
    match write_staged(dir, &name, text.as_bytes(), now) {
        Some(path) => check(&path, String::from(PASTED_NAME), true),
        None => refused(PASTED_NAME, Some(size), "couldn't keep the text"),
    }
}

/// The prompt to run and the images to hand the engine for `prompt` with `attachments`.
/// Images are marked `[image: path]` in the text (as the terminal does) and passed by path;
/// other files are listed for the model to read.
pub fn compose(prompt: &str, attachments: &[ChatAttachment]) -> (String, Vec<PathBuf>) {
    let mut text = if prompt.trim().is_empty() && !attachments.is_empty() {
        String::from(ONLY_ATTACHMENTS)
    } else {
        prompt.trim().to_owned()
    };
    let images: Vec<PathBuf> = attachments
        .iter()
        .filter(|a| a.kind == ChatAttachmentKind::Image)
        .map(|a| PathBuf::from(&a.path))
        .collect();
    let files: Vec<&ChatAttachment> = attachments
        .iter()
        .filter(|a| a.kind != ChatAttachmentKind::Image)
        .collect();
    if !images.is_empty() {
        text.push_str("\n\n");
        let marks: Vec<String> = images
            .iter()
            .map(|p| format!("[image: {}]", p.display()))
            .collect();
        text.push_str(&marks.join("\n"));
    }
    if !files.is_empty() {
        text.push_str("\n\n");
        text.push_str(FILES_HEADING);
        for file in files {
            let note = if file.kind == ChatAttachmentKind::Text {
                PASTED_NOTE
            } else {
                ""
            };
            text.push_str("\n- ");
            text.push_str(&file.path);
            text.push_str(note);
        }
    }
    (text, images)
}

/// A session's title as the person typed its first message: a saved session without a name
/// is called by the prompt the model got, all on one line, so the files listed for the model
/// and the image marks are cut off. A message of only attachments is called by their names.
pub fn typed_title(title: &str) -> String {
    let (text, files) = match title.split_once(&format!(" {FILES_HEADING}")) {
        Some((text, list)) => (text, list.split(" - ").map(str::trim).filter(|f| !f.is_empty()).collect::<Vec<_>>()),
        None => (title, Vec::new()),
    };
    let mut text = text.trim_end();
    let mut images = Vec::new();
    while let Some((before, image)) = text.rsplit_once("[image: ").and_then(|(before, mark)| Some((before, mark.strip_suffix(']')?))) {
        images.push(image);
        text = before.trim_end();
    }
    if (text.is_empty() || text == ONLY_ATTACHMENTS) && (!images.is_empty() || !files.is_empty()) {
        let name = |path: &str| {
            let path = path.strip_suffix(PASTED_NOTE).unwrap_or(path);
            Path::new(path).file_name().map_or_else(|| path.to_owned(), |n| n.to_string_lossy().into_owned())
        };
        return images.into_iter().rev().chain(files).map(name).collect::<Vec<_>>().join(", ");
    }
    text.to_owned()
}

/// The path in a line [`compose`] wrote for a picture ("[image: /tmp/a.png]").
fn image_mark(line: &str) -> Option<&str> {
    line.strip_prefix("[image: ").and_then(|rest| rest.strip_suffix(']'))
}

/// The other way round, for a saved turn: what you wrote and the files it carried, out of a
/// prompt [`compose`] made. A prompt it did not make comes back whole, with no files.
pub fn decompose(prompt: &str) -> (String, Vec<ChatAttachment>) {
    let (head, listed) = match prompt.rsplit_once("\n\nAttached files (read them at these paths):") {
        Some((head, list)) => (head, list.lines().filter_map(|l| l.strip_prefix("- ")).collect::<Vec<_>>()),
        None => (prompt, Vec::new()),
    };
    let (text, marks) = match head.rsplit_once("\n\n") {
        Some((text, marks)) if !marks.is_empty() && marks.lines().all(|l| image_mark(l).is_some()) => (text, marks.lines().filter_map(image_mark).collect()),
        _ => (head, Vec::new()),
    };
    let saved = |path: &str, kind: ChatAttachmentKind| ChatAttachment {
        name: if kind == ChatAttachmentKind::Text {
            String::from(PASTED_NAME)
        } else {
            display_name(Path::new(path))
        },
        path: path.to_owned(),
        kind,
        bytes: 0,
        lines: None,
    };
    let mut files: Vec<ChatAttachment> = marks.into_iter().map(|p| saved(p, ChatAttachmentKind::Image)).collect();
    files.extend(listed.into_iter().map(|line| match line.strip_suffix(" (pasted text)") {
        Some(path) => saved(path, ChatAttachmentKind::Text),
        None => saved(line, ChatAttachmentKind::File),
    }));
    let text = if !files.is_empty() && text == ONLY_ATTACHMENTS { "" } else { text };
    (text.to_owned(), files)
}

/// The private folder pasted files are kept in, under the engine's state folder.
pub fn staging_dir(state: &Path) -> PathBuf {
    state.join("chat-attachments")
}

/// Whether `path` is a pasted-text file written by [`stage_text`] under a staging folder.
fn is_staged_pasted_text(path: &Path) -> bool {
    let Some(file) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let Some(digits) = file.strip_prefix("pasted-text-").and_then(|s| s.strip_suffix(".txt")) else {
        return false;
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let Some(slot) = path.parent().and_then(|p| p.file_name()).and_then(|n| n.to_str()) else {
        return false;
    };
    let Some((stamp, idx)) = slot.split_once('-') else {
        return false;
    };
    !stamp.is_empty()
        && !idx.is_empty()
        && stamp.bytes().all(|b| b.is_ascii_digit())
        && idx.bytes().all(|b| b.is_ascii_digit())
}

/// Checks a file or folder before it is attached. Anything that is there is accepted: images go
/// to the agent as images, everything else as a path it reads with its own tools.
fn check(path: &Path, name: String, pasted_text: bool) -> ChatAttachResult {
    let Ok(meta) = std::fs::metadata(path) else {
        return refused(&name, None, "not found");
    };
    // A folder goes as a path like any big file: its size is not counted.
    let bytes = if meta.is_dir() { 0 } else { meta.len() };
    let ext = extension(path);
    let kind = if meta.is_dir() {
        ChatAttachmentKind::File
    } else if pasted_text {
        ChatAttachmentKind::Text
    } else if IMAGE_EXTENSIONS.contains(&ext.as_str()) {
        ChatAttachmentKind::Image
    } else {
        ChatAttachmentKind::File
    };
    let lines = (kind == ChatAttachmentKind::Text && !meta.is_dir())
        .then(|| count_lines(path))
        .flatten();
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    ChatAttachResult::Ready {
        attachment: ChatAttachment {
            name,
            path: path.to_string_lossy().into_owned(),
            kind,
            bytes,
            lines,
        },
    }
}

/// The folder a session's copied attachments go in: `<state>/attachments/<session>`.
pub fn session_dir(state: &Path, session: &str) -> PathBuf {
    state.join("attachments").join(safe_name(session))
}

/// Copies the file or folder at `source` into `dir` (created private to this user) under its
/// own name, or `name-2`, `name-3` … when that is taken, and returns the copy's path. A folder
/// is copied whole; symbolic links inside it are left out, so nothing outside it is pulled in.
/// Blocking: run it off the UI thread.
pub fn keep_for_session(dir: &Path, source: &Path) -> std::io::Result<PathBuf> {
    let name = source.file_name().map_or_else(|| String::from("file"), |n| safe_name(&n.to_string_lossy()));
    std::fs::create_dir_all(dir)?;
    restrict(dir);
    let target = (1u32..1000)
        .map(|n| if n == 1 { dir.join(&name) } else { dir.join(format!("{name}-{n}")) })
        .find(|p| std::fs::symlink_metadata(p).is_err())
        .ok_or_else(|| std::io::Error::new(ErrorKind::AlreadyExists, "too many copies"))?;
    copy_tree(source, &target, 0)?;
    Ok(target)
}

/// How deep a folder copy goes before it stops (a guard against runaway trees).
const COPY_DEPTH: u32 = 32;

fn copy_tree(from: &Path, to: &Path, depth: u32) -> std::io::Result<()> {
    if std::fs::metadata(from)?.is_dir() {
        std::fs::create_dir(to)?;
        if depth >= COPY_DEPTH {
            return Ok(());
        }
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            if entry.file_type()?.is_symlink() {
                continue;
            }
            copy_tree(&entry.path(), &to.join(entry.file_name()), depth.saturating_add(1))?;
        }
        Ok(())
    } else {
        std::fs::copy(from, to).map(|_| ())
    }
}

fn refused(name: &str, bytes: Option<u64>, reason: &str) -> ChatAttachResult {
    ChatAttachResult::Refused {
        name: name.to_owned(),
        bytes,
        reason: reason.to_owned(),
    }
}

fn display_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.to_string_lossy().into_owned(),
        |n| n.to_string_lossy().into_owned(),
    )
}

fn extension(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn count_lines(path: &Path) -> Option<u64> {
    let text = std::fs::read_to_string(path).ok()?;
    let lines = text.lines().count();
    u64::try_from(lines.max(1)).ok()
}

/// A file name that can't leave the staging folder: the last path part, without leading
/// dots, at most 120 characters; "file" when nothing is left.
fn safe_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let trimmed: String = last
        .trim_start_matches('.')
        .chars()
        .filter(|c| !c.is_control())
        .take(120)
        .collect();
    if trimmed.trim().is_empty() {
        String::from("file")
    } else {
        trimmed
    }
}

/// Writes `bytes` to a fresh file named after `name` in `dir` (private to this user), after
/// clearing staged files older than a week.
fn write_staged(dir: &Path, name: &str, bytes: &[u8], now: SystemTime) -> Option<PathBuf> {
    std::fs::create_dir_all(dir).ok()?;
    restrict(dir);
    prune(dir, now);
    let stamp = now
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    // A folder per paste keeps the file's own name, which is what the model and the chip see.
    let folder = (0u32..100)
        .map(|n| dir.join(format!("{stamp}-{n}")))
        .find(|p| std::fs::create_dir(p).is_ok())?;
    let path = folder.join(name);
    std::fs::write(&path, bytes).ok()?;
    restrict_file(&path);
    Some(path)
}

#[cfg(unix)]
fn restrict(dir: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
}

#[cfg(not(unix))]
fn restrict(_dir: &Path) {}

#[cfg(unix)]
fn restrict_file(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
fn restrict_file(_path: &Path) {}

fn prune(dir: &Path, now: SystemTime) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|at| now.duration_since(at).ok())
            .is_some_and(|age| age > STAGE_KEEP);
        if old {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Standard base64 (with or without padding); `None` on anything else.
fn decode_base64(data: &str) -> Option<Vec<u8>> {
    fn value(c: u8) -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some(u32::from(c.checked_sub(b'A')?)),
            b'a'..=b'z' => Some(u32::from(c.checked_sub(b'a')?).checked_add(26)?),
            b'0'..=b'9' => Some(u32::from(c.checked_sub(b'0')?).checked_add(52)?),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let clean: Vec<u8> = data.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let body = clean
        .strip_suffix(b"==")
        .or_else(|| clean.strip_suffix(b"="))
        .unwrap_or(&clean);
    let mut out = Vec::with_capacity(body.len().saturating_mul(3) / 4);
    for chunk in body.chunks(4) {
        let mut acc: u32 = 0;
        for &c in chunk {
            acc = (acc << 6) | value(c)?;
        }
        let bytes = acc.to_be_bytes();
        match chunk.len() {
            4 => out.extend_from_slice(bytes.get(1..4)?),
            3 => {
                let v = (acc << 6).to_be_bytes();
                out.extend_from_slice(v.get(1..3)?);
            }
            2 => {
                let v = (acc << 12).to_be_bytes();
                out.extend_from_slice(v.get(1..2)?);
            }
            _ => return None,
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready(result: ChatAttachResult) -> ChatAttachment {
        match result {
            ChatAttachResult::Ready { attachment } => attachment,
            ChatAttachResult::Refused { reason, .. } => panic!("refused: {reason}"),
        }
    }

    fn reason(result: ChatAttachResult) -> String {
        match result {
            ChatAttachResult::Ready { .. } => panic!("expected a refusal"),
            ChatAttachResult::Refused { reason, .. } => reason,
        }
    }

    #[test]
    fn base64_round_trips_every_padding() {
        assert_eq!(decode_base64("aGVsbG8=").unwrap(), b"hello");
        assert_eq!(decode_base64("aGVsbA==").unwrap(), b"hell");
        assert_eq!(decode_base64("aGVs").unwrap(), b"hel");
        assert_eq!(decode_base64("aGVsbG8").unwrap(), b"hello");
        assert_eq!(decode_base64("").unwrap(), b"");
        assert!(decode_base64("a").is_none());
        assert!(decode_base64("a$==").is_none());
    }

    #[test]
    fn kinds_come_from_extension_and_content() {
        let dir = tempfile::tempdir().unwrap();
        let png = dir.path().join("shot.PNG");
        std::fs::write(&png, [0x89, b'P', b'N', b'G', 0, 0]).unwrap();
        let css = dir.path().join("tokens.css");
        std::fs::write(&css, "a { color: red }\n").unwrap();
        let pdf = dir.path().join("spec.pdf");
        std::fs::write(&pdf, [b'%', b'P', b'D', b'F', 0]).unwrap();
        let bin = dir.path().join("clip.mov");
        std::fs::write(&bin, [0, 1, 2, 3]).unwrap();

        assert_eq!(ready(check_path(&png)).kind, ChatAttachmentKind::Image);
        let file = ready(check_path(&css));
        assert_eq!(file.kind, ChatAttachmentKind::File);
        assert_eq!(file.name, "tokens.css");
        assert_eq!(file.lines, None);
        assert_eq!(ready(check_path(&pdf)).kind, ChatAttachmentKind::File);
        assert_eq!(ready(check_path(&bin)).kind, ChatAttachmentKind::File);
        assert_eq!(
            reason(check_path(&dir.path().join("gone.txt"))),
            "not found"
        );
    }

    #[test]
    fn large_files_and_folders_are_taken() {
        let dir = tempfile::tempdir().unwrap();
        let big = dir.path().join("big.mov");
        let file = std::fs::File::create(&big).unwrap();
        file.set_len(MAX_BYTES + 1).unwrap();
        assert_eq!(ready(check_path(&big)).bytes, MAX_BYTES + 1);
        assert_eq!(ready(check_path(dir.path())).bytes, 0);
    }

    #[test]
    fn a_kept_file_or_folder_is_copied_under_the_session() {
        let src = tempfile::tempdir().unwrap();
        let state = tempfile::tempdir().unwrap();
        let file = src.path().join("clip.mov");
        std::fs::write(&file, b"frames").unwrap();
        let folder = src.path().join("build");
        std::fs::create_dir_all(folder.join("sub")).unwrap();
        std::fs::write(folder.join("sub").join("a.txt"), b"a").unwrap();
        let dir = session_dir(state.path(), "7");
        let copy = keep_for_session(&dir, &file).unwrap();
        assert_eq!(copy, dir.join("clip.mov"));
        assert_eq!(std::fs::read(&copy).unwrap(), b"frames");
        assert_eq!(keep_for_session(&dir, &file).unwrap(), dir.join("clip.mov-2"));
        let tree = keep_for_session(&dir, &folder).unwrap();
        assert_eq!(std::fs::read(tree.join("sub").join("a.txt")).unwrap(), b"a");
        assert!(file.exists(), "the original stays");
        assert!(keep_for_session(&dir, &src.path().join("gone")).is_err());
    }

    #[test]
    fn staged_data_keeps_its_name_and_cannot_escape() {
        let dir = tempfile::tempdir().unwrap();
        let now = SystemTime::now();
        let a = ready(stage_data(
            dir.path(),
            "../../evil/shot.png",
            "iVBORw0K",
            now,
        ));
        assert_eq!(a.name, "shot.png");
        assert_eq!(a.kind, ChatAttachmentKind::Image);
        let root = std::fs::canonicalize(dir.path()).unwrap();
        assert!(Path::new(&a.path).starts_with(&root));
        // The same name twice gets two files.
        let b = ready(stage_data(dir.path(), "shot.png", "iVBORw0K", now));
        assert_ne!(a.path, b.path);
        assert_eq!(
            reason(stage_data(dir.path(), "x.png", "%%%", now)),
            "couldn't read the file"
        );
        assert_eq!(safe_name(".."), "file");
        assert_eq!(safe_name(".env"), "env");
    }

    #[test]
    fn pasted_text_counts_lines() {
        let dir = tempfile::tempdir().unwrap();
        let t = ready(stage_text(
            dir.path(),
            "one\ntwo\nthree\n",
            SystemTime::now(),
        ));
        assert_eq!(t.kind, ChatAttachmentKind::Text);
        assert_eq!(t.name, "Pasted text");
        assert_eq!(t.lines, Some(3));
    }

    #[test]
    fn old_staged_files_are_cleared() {
        let dir = tempfile::tempdir().unwrap();
        let then = SystemTime::now();
        let a = ready(stage_text(dir.path(), "old", then));
        let later = then + STAGE_KEEP + Duration::from_mins(1);
        let _ = ready(stage_text(dir.path(), "new", later));
        assert!(!Path::new(&a.path).exists());
    }

    #[test]
    fn compose_marks_images_and_lists_files() {
        let image = ChatAttachment {
            name: "shot.png".into(),
            path: "/tmp/a/shot.png".into(),
            kind: ChatAttachmentKind::Image,
            bytes: 10,
            lines: None,
        };
        let file = ChatAttachment {
            name: "tokens.css".into(),
            path: "/tmp/b/tokens.css".into(),
            kind: ChatAttachmentKind::File,
            bytes: 10,
            lines: None,
        };
        let text = ChatAttachment {
            name: "Pasted text".into(),
            path: "/tmp/c/pasted-text-1.txt".into(),
            kind: ChatAttachmentKind::Text,
            bytes: 10,
            lines: Some(2),
        };
        let (prompt, images) = compose("  Match this  ", &[image, file, text]);
        assert_eq!(images, vec![PathBuf::from("/tmp/a/shot.png")]);
        assert_eq!(
            prompt,
            "Match this\n\n[image: /tmp/a/shot.png]\n\nAttached files (read them at these paths):\n- /tmp/b/tokens.css\n- /tmp/c/pasted-text-1.txt (pasted text)"
        );
        let (only, _) = compose(" ", &[]);
        assert_eq!(only, "");
    }

    #[test]
    fn a_title_made_from_a_saved_prompt_is_what_was_typed() {
        let one_line = |prompt: &str| prompt.split_whitespace().collect::<Vec<_>>().join(" ");
        let image = ChatAttachment {
            name: String::new(),
            path: "/tmp/a/shot.png".into(),
            kind: ChatAttachmentKind::Image,
            bytes: 0,
            lines: None,
        };
        let file = ChatAttachment { path: "/tmp/w/src/app.js".into(), kind: ChatAttachmentKind::File, ..image.clone() };
        let (prompt, _) = compose("look at @app.js", &[image.clone(), file.clone()]);
        assert_eq!(typed_title(&one_line(&prompt)), "look at @app.js");
        let (only, _) = compose("", &[image, file]);
        assert_eq!(typed_title(&one_line(&only)), "shot.png, app.js");
        assert_eq!(typed_title("Fix the flaky test"), "Fix the flaky test");
    }

    #[test]
    fn a_saved_prompt_gives_back_its_text_and_files() {
        let image = ChatAttachment { name: "shot.png".into(), path: "/tmp/a/shot.png".into(), kind: ChatAttachmentKind::Image, bytes: 1, lines: None };
        let file = ChatAttachment { name: "tokens.css".into(), path: "/tmp/b/tokens.css".into(), kind: ChatAttachmentKind::File, bytes: 1, lines: None };
        let (prompt, _) = compose("Match this", &[image.clone(), file.clone()]);
        let (text, files) = decompose(&prompt);
        assert_eq!(text, "Match this");
        assert_eq!(files.iter().map(|f| (f.path.as_str(), f.kind)).collect::<Vec<_>>(), [("/tmp/a/shot.png", ChatAttachmentKind::Image), ("/tmp/b/tokens.css", ChatAttachmentKind::File)]);
        let (only, _) = compose("", &[file]);
        assert_eq!(decompose(&only).0, "", "the stand-in words are not shown as yours");
        assert_eq!(decompose("plain\n\nsecond paragraph").0, "plain\n\nsecond paragraph");
    }

    #[test]
    fn a_message_of_only_attachments_still_asks_something() {
        let file = ChatAttachment {
            name: "a.txt".into(),
            path: "/tmp/a.txt".into(),
            kind: ChatAttachmentKind::File,
            bytes: 1,
            lines: None,
        };
        let (prompt, _) = compose("", &[file]);
        assert!(prompt.starts_with(ONLY_ATTACHMENTS));
    }

    #[test]
    fn stage_bytes_and_rechecked_pasted_text_keep_their_metadata() {
        let dir = tempfile::tempdir().unwrap();
        let now = SystemTime::now();
        let img = ready(stage_bytes(dir.path(), "screenshot.png", b"\x89PNG\r\n\x1a\n", now));
        assert_eq!(img.kind, ChatAttachmentKind::Image);
        assert_eq!(img.name, "screenshot.png");

        let pasted = ready(stage_text(dir.path(), "alpha\nbeta\ngamma\n", now));
        let rechecked = ready(check_path(Path::new(&pasted.path)));
        assert_eq!(rechecked.kind, ChatAttachmentKind::Text);
        assert_eq!(rechecked.name, PASTED_NAME);
        assert_eq!(rechecked.lines, Some(3));

        let (prompt, _) = compose("Explain this", &[rechecked]);
        let (text, files) = decompose(&prompt);
        assert_eq!(text, "Explain this");
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].kind, ChatAttachmentKind::Text);
        assert_eq!(files[0].name, PASTED_NAME);
    }
}
