//! The "Media & attachments" samples: the design's files written to a folder under the system's
//! temp folder (embedded in the app), a disk that reports the design's sizes for them, and the
//! sets the frames open. The files are real: pictures, a recording, a PDF, code and a recording
//! of sound decode through the same ports as any file.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::fixture::{dark_mode, exited, route, run};
use super::media::{system_services, DiskFiles};
use crate::application::media::{Files, MediaError, MediaFrame, Opening, Services};
use crate::domain::attachment::Bytes;
use crate::domain::media::{Facts, Item, Kind, Platform};
use crate::domain::transcript::{Noun, Outcome, Reading, ReplyState, Step, Transcript};

/// The sample files: name, bytes, and the size the design says it has (when it differs).
const FILES: [(&str, &[u8], Option<u64>); 8] = [
    ("appearance-dark.png", include_bytes!("../../assets/media/appearance-dark.png"), Some(212_000)),
    ("appearance-light.png", include_bytes!("../../assets/media/appearance-light.png"), None),
    ("appearance-switch.webm", include_bytes!("../../assets/media/appearance-switch.webm"), Some(1_100_000)),
    ("settings-recording.mp4", include_bytes!("../../assets/media/settings-recording.mp4"), Some(18_000_000)),
    ("ui-spec.pdf", include_bytes!("../../assets/media/ui-spec.pdf"), Some(2_400_000)),
    ("theme-tokens.css", include_bytes!("../../assets/media/theme-tokens.css"), Some(4_000)),
    ("NOTES.md", include_bytes!("../../assets/media/NOTES.md"), Some(2_000)),
    ("voice-note.m4a", include_bytes!("../../assets/media/voice-note.m4a"), Some(760_000)),
];

/// Sample files that are not real: a design file and a program, a few bytes with the size the
/// design says, and a PDF that is damaged.
const STUBS: [(&str, &[u8], u64); 3] = [
    ("Appearance.fig", b"fig-kiwi\0\0\0\0", 31_000_000),
    ("flashboard-setup.exe", b"MZ\0\0", 84_000_000),
    ("broken/ui-spec.pdf", b"%PDF-1.7 \0 not a document", 2_400_000),
];

/// A sample file's bytes, by name ("appearance-dark.png"): the side pane's sample page uses
/// the same pictures, so they are in the app once.
pub fn bytes(name: &str) -> Option<&'static [u8]> {
    FILES.iter().find(|(n, ..)| *n == name).map(|(_, bytes, _)| *bytes)
}

/// The folder the samples are written to.
pub fn folder() -> PathBuf {
    std::env::temp_dir().join("flashboard-media-sample")
}

/// Writes the sample files (once per run is enough: an existing file of the right size stays).
pub fn write() -> PathBuf {
    let dir = folder();
    let _ = std::fs::create_dir_all(dir.join("broken"));
    for (name, bytes, _) in FILES.iter().map(|(n, b, s)| (n, b, s)).chain(STUBS.iter().map(|(n, b, _)| (n, b, &None))) {
        let path = dir.join(name);
        if std::fs::metadata(&path).ok().map(|m| m.len()) != Some(bytes.len() as u64) {
            let _ = std::fs::write(&path, bytes);
        }
    }
    dir
}

/// The design's sizes for the sample files, by name.
fn size_of(name: &str) -> Option<u64> {
    FILES.iter().find(|(n, ..)| *n == name).and_then(|(.., s)| *s).or_else(|| STUBS.iter().find(|(n, ..)| n.rsplit('/').next() == Some(name)).map(|(.., s)| *s))
}

/// The disk, with the design's sizes and dates for the sample files.
pub struct SampleFiles(DiskFiles);

impl Files for SampleFiles {
    fn inspect(&self, path: &Path) -> Result<(Facts, Option<u32>), MediaError> {
        let (mut facts, mode) = self.0.inspect(path)?;
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if let Some(size) = size_of(&name) {
            facts.size = Some(Bytes(size));
        }
        facts.added = Some(if name.ends_with(".exe") { "Written by Codex · today, 2:31 PM" } else { "Today, 2:24 PM" }.into());
        if name.ends_with(".exe") {
            facts.format = Some("Windows program".into());
            facts.location = Some("C:\\Users\\ridho\\src\\jev-switch\\dist\\flashboard-setup.exe".into());
        } else if path.starts_with(folder()) {
            facts.location = Some(format!("~/.local/state/jev-router/attachments/dark-mode-toggle/{name}").into());
        }
        Ok((facts, mode))
    }

    fn read_text(&self, path: &Path, limit: u64) -> Result<(String, u64), MediaError> {
        let (text, size) = self.0.read_text(path, limit)?;
        Ok((text, size_of(&path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).unwrap_or(size)))
    }
}

/// The preview's ports over the sample disk, with the real decoders.
pub fn services() -> Services {
    Services { files: Arc::new(SampleFiles(DiskFiles)), ..system_services() }
}

/// What the design's chips and strips know about a sample file before it is read.
fn known(name: &str) -> Facts {
    let size = size_of(name).map(Bytes);
    match name {
        "appearance-dark.png" | "appearance-light.png" => Facts { size, dimensions: Some((1440, 900)), ..Facts::default() },
        "appearance-switch.webm" => Facts { size, dimensions: Some((1280, 800)), seconds: Some(6.0), ..Facts::default() },
        "settings-recording.mp4" => Facts { size, seconds: Some(38.0), ..Facts::default() },
        "voice-note.m4a" => Facts { size, seconds: Some(48.0), ..Facts::default() },
        "ui-spec.pdf" => Facts { size, pages: Some(14), ..Facts::default() },
        _ => Facts { size, ..Facts::default() },
    }
}

fn item(dir: &Path, name: &str, sent: Option<&str>) -> Item {
    let mut it = Item::new(Arc::<Path>::from(dir.join(name)), Some(0o644));
    it.sent = sent.map(Arc::from);
    it.facts = known(name);
    it
}

/// What the reply made in the turn: the screenshot and the recording.
pub fn made() -> Vec<Item> {
    let dir = folder();
    vec![item(&dir, "appearance-dark.png", None), item(&dir, "appearance-switch.webm", None)]
}

/// What the You turn carries: one of every kind the preview handles.
pub fn sent() -> Vec<Item> {
    let dir = folder();
    let path = Some("As a path. Claude can open it with its tools.");
    vec![
        item(&dir, "settings-recording.mp4", path),
        item(&dir, "ui-spec.pdf", None),
        item(&dir, "theme-tokens.css", None),
        item(&dir, "NOTES.md", None),
        item(&dir, "voice-note.m4a", path),
        item(&dir, "Appearance.fig", path),
    ]
}

/// What a frame opens: its set, the place in it, and where video or audio starts.
pub fn opening(frame: MediaFrame) -> Option<Opening> {
    let dir = write();
    let (items, index, at) = match frame {
        MediaFrame::Turn | MediaFrame::TurnFocus => return None,
        MediaFrame::Image => (made(), 0, 0.0),
        MediaFrame::Video => (made(), 1, 2.0),
        MediaFrame::Pdf => (sent(), 1, 0.0),
        MediaFrame::Code => (sent(), 2, 0.0),
        MediaFrame::Markdown => (sent(), 3, 0.0),
        MediaFrame::Audio => (sent(), 4, 19.0),
        MediaFrame::File => (sent(), 5, 0.0),
        MediaFrame::Broken => {
            let mut set = sent();
            set[1] = item(&dir, "broken/ui-spec.pdf", Some("As a path. The agent couldn't read it either."));
            (set, 1, 0.0)
        }
        MediaFrame::Program => (vec![item(&dir, "flashboard-setup.exe", None)], 0, 0.0),
    };
    let platform = if frame == MediaFrame::Program { Platform::Windows } else { Platform::Mac };
    Some(Opening { items, index, at, platform })
}

/// Whether a sample item is a picture or a video, for the strip.
pub fn is_picture(item: &Item) -> bool {
    matches!(item.kind, Kind::Image | Kind::Video)
}

/// The design's session: you attached a recording, a spec and notes, and Claude answers with the
/// dark and light pictures of the page it changed (they are real files, found by their paths).
pub fn transcript() -> Transcript {
    let transcript = dark_mode(false);
    let head = transcript.head().clone();
    let mut turn = transcript.turns()[0].clone();
    turn.ask.text = "Here's the recording, the spec and my notes. Match the Appearance page to them, then show me.".into();
    let folder = folder();
    let shown = |name: &str| format!("![{name}]({})", folder.join(name).display());
    if let Some(reply) = turn.reply.as_mut() {
        reply.steps = vec![
            route("Claude", "Sonnet 5.5", "has a PDF \u{b7} 90% sure"),
            Step::Read(Reading { files: 3, searches: 0, commands: 0, reading: 0, failed: 0, noun: Noun::File }),
            Step::Edit { path: "src/screens/settings/Appearance.svelte".into(), added: 38, removed: 11 },
            run("pnpm playwright test appearance --video on", exited(0, 6200)),
        ];
        reply.body = format!(
            "Theme now comes first, as the spec has it. Here it is in dark, and the test run recorded the switch.\n\n{} {}\n",
            shown("appearance-dark.png"),
            shown("appearance-switch.webm")
        );
        if let ReplyState::Done(Outcome::Answered { worked, .. }) = &mut reply.state {
            *worked = std::time::Duration::from_secs(72);
        }
    }
    Transcript::with_turns(head, vec![turn])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_frame_but_the_turn_opens_a_set() {
        for (frame, name) in MediaFrame::ALL {
            let opening = opening(frame);
            assert_eq!(opening.is_none(), matches!(frame, MediaFrame::Turn | MediaFrame::TurnFocus), "{name}");
            if let Some(o) = opening {
                assert!(o.index < o.items.len(), "{name}");
            }
        }
    }

    #[test]
    fn the_sample_disk_reports_the_designs_sizes() {
        let dir = write();
        let (facts, _) = SampleFiles(DiskFiles).inspect(&dir.join("theme-tokens.css")).expect("a sample file");
        assert_eq!(facts.size, Some(Bytes(4_000)));
        assert_eq!(facts.lines, Some(29));
        assert_eq!(facts.format.as_deref(), Some("CSS"));
        assert_eq!(MediaFrame::parse("media-pdf"), Some(MediaFrame::Pdf));
    }
}
