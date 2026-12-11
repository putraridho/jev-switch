//! What a file is to the editor: text it can edit, media the preview shows, another binary, or
//! a text too big to edit.

/// Over this many bytes a file opens read-only.
pub const MAX_BYTES: u64 = 2 * 1024 * 1024;
/// Over this many lines a file opens read-only.
pub const MAX_LINES: usize = 20_000;

/// What the editor does with a file.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FileKind {
    /// Opens in the editor.
    Text,
    /// A picture, PDF, audio or video: opens in the media preview.
    Media,
    /// Another binary: its size and Open in default app.
    Binary,
    /// Text over 2 MB or 20,000 lines: opens read-only.
    TooBig,
}

/// Extensions the media preview opens.
const MEDIA: [&str; 16] = ["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "ico", "pdf", "mp3", "wav", "ogg", "flac", "mp4", "mov", "webm"];

/// Extensions the system runs as a program when a file is opened.
const PROGRAMS: [&str; 14] = ["exe", "bat", "cmd", "com", "msi", "ps1", "vbs", "scr", "command", "app", "desktop", "appimage", "jar", "lnk"];

/// Whether opening the file in the default app would run it: a program's extension, or the
/// executable bit (`executable`, from the disk). The pane never opens those.
pub fn is_program(name: &str, executable: bool) -> bool {
    let ext = name.rsplit_once('.').map(|(_, ext)| ext.to_ascii_lowercase()).unwrap_or_default();
    executable || PROGRAMS.contains(&ext.as_str())
}

/// Sorts a file from its name, its size, its line count and whether its bytes are text.
pub fn classify(name: &str, bytes: u64, lines: usize, text: bool) -> FileKind {
    let ext = name.rsplit_once('.').map(|(_, ext)| ext.to_ascii_lowercase()).unwrap_or_default();
    if MEDIA.contains(&ext.as_str()) {
        FileKind::Media
    } else if !text {
        FileKind::Binary
    } else if bytes > MAX_BYTES || lines > MAX_LINES {
        FileKind::TooBig
    } else {
        FileKind::Text
    }
}

/// Whether bytes read as text: valid UTF-8 with no NUL in them.
pub fn is_text(bytes: &[u8]) -> bool {
    !bytes.contains(&0) && std::str::from_utf8(bytes).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_sort_by_name_size_and_bytes() {
        assert_eq!(classify("Appearance.svelte", 900, 23, true), FileKind::Text);
        assert_eq!(classify("shot.PNG", 900, 0, false), FileKind::Media);
        assert_eq!(classify("logo.svg", 900, 3, true), FileKind::Media);
        assert_eq!(classify("app.wasm", 900, 0, false), FileKind::Binary);
        assert_eq!(classify("big.json", MAX_BYTES + 1, 10, true), FileKind::TooBig);
        assert_eq!(classify("long.txt", 10, MAX_LINES + 1, true), FileKind::TooBig);
        assert!(is_text("héllo\n".as_bytes()));
        assert!(!is_text(&[0x68, 0x00]));
        assert!(!is_text(&[0xff, 0xfe]));
        assert!(is_program("setup.EXE", false));
        assert!(is_program("Run.command", false));
        assert!(is_program("tool", true));
        assert!(!is_program("shot.png", false));
    }
}
