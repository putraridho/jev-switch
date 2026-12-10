//! Attachments' adapters: the [`Reader`] that looks at a dropped or picked file on disk (its
//! size, whether it is a folder, whether its first bytes are text), and the design's sample
//! trays. Run the reader on the background executor; it reads at most [`SNIFF`] bytes.

use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::PathBuf;

use crate::domain::attachment::{Attachment, Bytes, Limits, Probe, ReadError, Reader, Tray};

/// How much of a file is read to tell text from binary.
pub const SNIFF: usize = 8 * 1024;

/// Reads files from the local disk.
#[derive(Clone, Copy, Debug, Default)]
pub struct DiskReader;

impl Reader for DiskReader {
    type Location = PathBuf;

    fn probe(&self, at: &PathBuf) -> Result<Probe, ReadError> {
        let meta = std::fs::metadata(at).map_err(error)?;
        if meta.is_dir() {
            return Ok(Probe { size: Bytes(0), folder: true, text: false });
        }
        let mut head = Vec::with_capacity(SNIFF.min(meta.len() as usize));
        File::open(at).map_err(error)?.take(SNIFF as u64).read_to_end(&mut head).map_err(error)?;
        Ok(Probe { size: Bytes(meta.len()), folder: false, text: looks_like_text(&head) })
    }
}

fn error(e: std::io::Error) -> ReadError {
    match e.kind() {
        ErrorKind::NotFound => ReadError::Missing,
        _ => ReadError::Unopenable,
    }
}

/// UTF-8 with no NUL byte; a character cut off at the end of the sample still counts.
pub fn looks_like_text(head: &[u8]) -> bool {
    if head.contains(&0) {
        return false;
    }
    match std::str::from_utf8(head) {
        Ok(_) => true,
        Err(e) => e.error_len().is_none(),
    }
}

/// The tray the "Attachments" frames draw: a screenshot, a stylesheet, a PDF still being read
/// and a recording over the size limit.
pub fn sample_tray() -> Tray {
    tray_of(false)
}

/// The wide frames' tray: the same, with 84 pasted lines after the stylesheet.
pub fn sample_tray_wide() -> Tray {
    tray_of(true)
}

fn tray_of(pasted: bool) -> Tray {
    let mut tray = Tray::new(Limits::DEFAULT);
    let image = |size| Ok(Probe { size: Bytes(size), folder: false, text: false });
    let shot = tray.begin("settings-dark.png");
    tray.probed(shot, image(1_200_000));
    let css = tray.begin("theme-tokens.css");
    tray.probed(css, Ok(Probe { size: Bytes(4_000), folder: false, text: true }));
    if pasted {
        tray.paste(84, Bytes(3_100));
    }
    let pdf = tray.begin("ui-spec.pdf");
    tray.sized(pdf, Bytes(2_400_000));
    let mov = tray.begin("screen-recording.mov");
    tray.probed(mov, image(212_000_000));
    tray
}

/// The tray of "Attachment errors": a recording over the size limit, a screenshot that was
/// moved, a file that cannot be opened and a log that is fine.
pub fn sample_tray_refused() -> Tray {
    let mut tray = Tray::new(Limits::DEFAULT);
    let mov = tray.begin("toggle-flicker-recording.mov");
    tray.probed(mov, Ok(Probe { size: Bytes(212_000_000), folder: false, text: false }));
    let moved = tray.begin("old-screenshot.png");
    tray.probed(moved, Err(ReadError::Missing));
    let locked = tray.begin("id_ed25519");
    tray.probed(locked, Err(ReadError::Unopenable));
    let log = tray.begin("tauri-dev.log");
    tray.probed(log, Ok(Probe { size: Bytes(38_000), folder: false, text: true }));
    tray
}

/// What the "Attach · Sent" frame's message carries: the screenshot, the stylesheet and 84
/// pasted lines.
pub fn sample_sent() -> Vec<Attachment> {
    let mut tray = sample_tray();
    let drop: Vec<_> = tray.items().iter().skip(2).map(|a| a.id).collect();
    for id in drop {
        tray.remove(id);
    }
    tray.paste(84, Bytes(3_100));
    tray.take_for_send(false).unwrap_or_default()
}

/// The providers that read images, for the routing note under the prompt.
pub const IMAGE_READERS: [&str; 3] = ["Claude", "Codex", "Antigravity"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_samples_match_the_frames() {
        let tray = sample_tray();
        let metas: Vec<_> = tray.items().iter().map(Attachment::meta).collect();
        assert_eq!(metas, ["1.2 MB", "4 KB", "Reading · 2.4 MB", "212 MB · over 20 MB, remove to send"]);
        assert_eq!(tray.routing_note(&IMAGE_READERS).as_deref(), Some("Images narrow Auto to Claude, Codex, Antigravity"));
        let sent: Vec<_> = sample_sent().iter().map(|a| a.name.to_string()).collect();
        assert_eq!(sent, ["settings-dark.png", "theme-tokens.css", "Pasted text"]);
    }

    #[test]
    fn text_is_utf8_without_nul() {
        assert!(looks_like_text(b"fn main() {}\n"));
        assert!(looks_like_text("héllo".as_bytes()));
        assert!(looks_like_text(&"é".as_bytes()[..1]), "cut mid-character");
        assert!(!looks_like_text(b"\x89PNG\r\n\x1a\n\0\0"));
        assert!(!looks_like_text(&[0xff, 0xfe, 0x41]));
        assert!(looks_like_text(b""));
    }

    #[test]
    fn probes_files_folders_and_missing_ones() {
        let dir = std::env::temp_dir().join(format!("flashboard-attach-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("notes.md");
        assert!(std::fs::write(&file, "# Notes\n").is_ok());
        assert_eq!(DiskReader.probe(&file), Ok(Probe { size: Bytes(8), folder: false, text: true }));
        assert_eq!(DiskReader.probe(&dir).map(|p| p.folder), Ok(true));
        assert_eq!(DiskReader.probe(&dir.join("gone")), Err(ReadError::Missing));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
