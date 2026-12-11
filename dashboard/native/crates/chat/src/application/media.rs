//! The preview's ports: what it needs from outside (the disk, a video decoder, a PDF renderer,
//! the system's apps), each small, so tests use fakes and a missing decoder is a state, not a
//! failure of the app.

use std::path::Path;
use std::sync::Arc;

use crate::domain::media::{excerpt, kind_of, Facts, Item, Kind, Platform, EXCERPT_OVER};

/// A picture as bytes in a format GPUI draws (PNG, JPEG, BMP): a video's frame, a PDF's page.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Picture {
    /// The encoded bytes.
    pub bytes: Vec<u8>,
    /// Their format.
    pub format: PictureFormat,
    /// Its size in pixels.
    pub size: (u32, u32),
}

/// How a [`Picture`] is encoded.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PictureFormat {
    /// PNG.
    Png,
    /// A 32-bit BMP (what a PDF page's pixels come as).
    Bmp,
}

/// Why a read or a decode failed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MediaError {
    /// The file is gone.
    Missing,
    /// The file is there but couldn't be read or decoded (damaged, or still being written).
    Unreadable,
    /// Nothing on this computer can decode this kind: the preview says so and offers Open in
    /// default app. The line is what to tell the user ("PDF preview needs the pdfium library").
    Unavailable(String),
}

/// Looks at a file on disk, off the UI thread.
pub trait Files: Send + Sync + 'static {
    /// What is known about the file: size, picture dimensions, lines. Also its mode bits.
    fn inspect(&self, path: &Path) -> Result<(Facts, Option<u32>), MediaError>;

    /// A text file's text, and its size: the first `limit` bytes of it.
    fn read_text(&self, path: &Path, limit: u64) -> Result<(String, u64), MediaError>;
}

/// Decodes video and audio. Frames are drawn as images; there is no sound out of Flashboard.
pub trait MediaPlayer: Send + Sync + 'static {
    /// The length and dimensions of a video or audio file.
    fn probe(&self, path: &Path) -> Result<Facts, MediaError>;

    /// The frame at `seconds`, scaled to at most `width` pixels wide.
    fn frame_at(&self, path: &Path, seconds: f32, width: u32) -> Result<Picture, MediaError>;

    /// `count` loudness peaks (0 to 1) across an audio file, for the dots.
    fn peaks(&self, path: &Path, count: usize) -> Result<Vec<f32>, MediaError>;
}

/// Renders a PDF's pages.
pub trait PageRenderer: Send + Sync + 'static {
    /// How many pages the file has.
    fn pages(&self, path: &Path) -> Result<u32, MediaError>;

    /// Page `page` (from 0) rendered `width` pixels wide.
    fn render(&self, path: &Path, page: u32, width: u32) -> Result<Picture, MediaError>;

    /// The text of every page, for Copy.
    fn text(&self, path: &Path) -> Result<String, MediaError>;
}

/// Why the system's apps were not used.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DesktopError {
    /// Programs are never opened.
    Program,
    /// The system could not start the app.
    Failed,
}

/// The system's own apps: open a file in its default app, reveal it in the file manager.
pub trait Desktop: Send + Sync + 'static {
    /// Opens the file in its default app. Callers never pass a program: see [`open`].
    fn open(&self, path: &Path) -> Result<(), DesktopError>;

    /// Shows the file in the file manager.
    fn reveal(&self, path: &Path) -> Result<(), DesktopError>;
}

/// Opens `item` in its default app, unless it is a program: programs never reach the system.
pub fn open(desktop: &dyn Desktop, item: &Item) -> Result<(), DesktopError> {
    if item.kind == Kind::Program {
        return Err(DesktopError::Program);
    }
    desktop.open(&item.path)
}

/// The ports the preview uses, together.
#[derive(Clone)]
pub struct Services {
    /// The disk.
    pub files: Arc<dyn Files>,
    /// The video and audio decoder, when one is installed.
    pub player: Option<Arc<dyn MediaPlayer>>,
    /// The PDF renderer.
    pub pages: Arc<dyn PageRenderer>,
    /// The system's apps.
    pub desktop: Arc<dyn Desktop>,
}

/// A preview to open: the set, the place in it, and where video or audio starts.
#[derive(Clone, Debug)]
pub struct Opening {
    /// The files of the set.
    pub items: Vec<Item>,
    /// The file to open at.
    pub index: usize,
    /// Where a video or audio file starts, in seconds.
    pub at: f32,
    /// The words to use for the system's apps ("Reveal in Finder"): this computer's, or a frame's.
    pub platform: Platform,
}

/// Which of the "Media & attachments" frames a sample draws.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MediaFrame {
    /// M1/M2: a turn that carries media.
    Turn,
    /// M1: the same with the screenshot focused.
    TurnFocus,
    /// P1/P2: the image preview.
    Image,
    /// P3/P4: the video preview.
    Video,
    /// P5/P6: the PDF preview.
    Pdf,
    /// P7/P8: code.
    Code,
    /// P9/P10: Markdown.
    Markdown,
    /// P11/P12: audio.
    Audio,
    /// P13/P14: a file with no preview.
    File,
    /// P15/P16: a PDF that couldn't be read.
    Broken,
    /// P17/P18: a program.
    Program,
}

impl MediaFrame {
    /// Every frame with its name on the command line (`--chat media-image`).
    pub const ALL: [(Self, &'static str); 11] = [
        (Self::Turn, "media"),
        (Self::TurnFocus, "media-focus"),
        (Self::Image, "media-image"),
        (Self::Video, "media-video"),
        (Self::Pdf, "media-pdf"),
        (Self::Code, "media-code"),
        (Self::Markdown, "media-markdown"),
        (Self::Audio, "media-audio"),
        (Self::File, "media-file"),
        (Self::Broken, "media-broken"),
        (Self::Program, "media-program"),
    ];

    /// Reads a name from [`Self::ALL`].
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.iter().find(|(_, n)| n.eq_ignore_ascii_case(name)).map(|(frame, _)| *frame)
    }
}

/// What a file's body is once read.
#[derive(Clone, Debug, PartialEq)]
pub enum Body {
    /// Not read yet.
    Loading,
    /// An image drawn from its file.
    Image,
    /// A video's frame (the poster, then the frame at the playing position).
    Frame(Picture),
    /// Text: its lines to show and the line saying it was cut short.
    Text {
        /// The text shown.
        text: Arc<str>,
        /// "Showing the first 5000 lines of a 3 MB file."
        note: Option<String>,
    },
    /// A PDF: its page count and the first page.
    Pages {
        /// How many pages.
        count: u32,
        /// The first page, rendered.
        first: Picture,
    },
    /// Audio: its loudness peaks, 0 to 1.
    Wave(Vec<f32>),
    /// The fallback: nothing to draw but the facts.
    Fallback,
}

/// What reading a file found.
#[derive(Clone, Debug, PartialEq)]
pub struct Loaded {
    /// What it turned out to be.
    pub kind: Kind,
    /// What is known about it.
    pub facts: Facts,
    /// Its mode bits.
    pub mode: Option<u32>,
    /// Its body.
    pub body: Body,
    /// Why it can't be read or shown, in the words the fallback uses.
    pub broken: Option<String>,
}

/// The width a PDF page is rendered at: twice the 600 px column, for sharp text.
pub const PAGE_WIDTH: u32 = 1200;
/// The width a video frame is decoded at.
pub const FRAME_WIDTH: u32 = 1280;
/// How many dots wide the audio waveform is.
pub const WAVE_COLUMNS: usize = 88;

/// The line a failed read says in the fallback.
fn damaged(kind: Kind) -> String {
    match kind {
        Kind::Pdf => "Couldn't read this PDF. It may be damaged, or still being written.".to_owned(),
        Kind::Image => "Couldn't read this picture. It may be damaged, or still being written.".to_owned(),
        Kind::Video | Kind::Audio => "Couldn't read this recording. It may be damaged, or still being written.".to_owned(),
        _ => "Couldn't read this file. It may be damaged, or still being written.".to_owned(),
    }
}

/// Reads the file at `item.path` for its kind: inspects it, then loads what the kind shows.
/// Blocking: call it on the background executor. A decoder that isn't installed, or a file that
/// fails to read, is a [`Loaded`] with `broken` set, never an error: the fallback says why.
pub fn load(services: &Services, item: &Item) -> Loaded {
    let (mut facts, mode) = match services.files.inspect(&item.path) {
        Ok(found) => found,
        Err(error) => return Loaded { kind: item.kind, facts: Facts::default(), mode: None, body: Body::Fallback, broken: Some(match error {
            MediaError::Missing => "Moved or deleted since it was added.".to_owned(),
            _ => damaged(item.kind),
        }) },
    };
    let mut kind = kind_of(&item.name, mode);
    // Any UTF-8 text is code, whatever its name says.
    if kind == Kind::Other && services.files.read_text(&item.path, SNIFF).is_ok() {
        kind = Kind::Code;
    }
    let failed = |facts: Facts, error: MediaError| Loaded {
        kind,
        facts,
        mode,
        body: Body::Fallback,
        broken: Some(match error {
            MediaError::Unavailable(line) => line,
            MediaError::Missing => "Moved or deleted since it was added.".to_owned(),
            MediaError::Unreadable => damaged(kind),
        }),
    };
    let body = match kind {
        Kind::Image => Body::Image,
        Kind::Video => {
            let Some(player) = services.player.as_ref() else { return failed(facts, MediaError::Unavailable(NO_PLAYER.to_owned())) };
            match player.probe(&item.path).and_then(|found| {
                facts.seconds = found.seconds;
                facts.dimensions = found.dimensions;
                player.frame_at(&item.path, 0.0, FRAME_WIDTH)
            }) {
                Ok(frame) => Body::Frame(frame),
                Err(error) => return failed(facts, error),
            }
        }
        Kind::Audio => {
            let Some(player) = services.player.as_ref() else { return failed(facts, MediaError::Unavailable(NO_PLAYER.to_owned())) };
            match player.probe(&item.path).and_then(|found| {
                facts.seconds = found.seconds;
                player.peaks(&item.path, WAVE_COLUMNS)
            }) {
                Ok(peaks) => Body::Wave(peaks),
                Err(error) => return failed(facts, error),
            }
        }
        Kind::Pdf => match services.pages.pages(&item.path).and_then(|count| {
            facts.pages = Some(count);
            services.pages.render(&item.path, 0, PAGE_WIDTH).map(|first| Body::Pages { count, first })
        }) {
            Ok(body) => body,
            Err(error) => return failed(facts, error),
        },
        Kind::Code | Kind::Markdown => match services.files.read_text(&item.path, EXCERPT_OVER) {
            Ok((text, size)) => {
                let (shown, note) = excerpt(&text, size);
                Body::Text { text: Arc::from(shown), note }
            }
            Err(MediaError::Unreadable) => {
                // Not text after all: a binary with a text-like name falls back.
                return Loaded { kind: Kind::Other, facts, mode, body: Body::Fallback, broken: None };
            }
            Err(error) => return failed(facts, error),
        },
        Kind::Other | Kind::Program => Body::Fallback,
    };
    Loaded { kind, facts, mode, body, broken: None }
}

/// What a picture or video in the transcript looks like, for its tile.
#[derive(Clone, Debug, PartialEq)]
pub enum Appearance {
    /// Moved or deleted since the turn.
    Gone,
    /// There: its shape (width over height), a video's first frame and length.
    Ready {
        /// Width over height.
        ratio: f32,
        /// A video's first frame.
        poster: Option<Picture>,
        /// A video's length.
        seconds: Option<f32>,
    },
}

/// The width a tile's poster is decoded at (a 150 px row on a 2× screen needs far less).
pub const POSTER_WIDTH: u32 = 640;

/// Reads what the file at `item.path` looks like. Blocking: call it on the background executor.
pub fn appearance(services: &Services, item: &Item) -> Appearance {
    let facts = match services.files.inspect(&item.path) {
        Ok((facts, _)) => facts,
        Err(_) => return Appearance::Gone,
    };
    let ratio = |dims: Option<(u32, u32)>| dims.filter(|(_, h)| *h > 0).map_or(1.6, |(w, h)| w as f32 / h as f32);
    match item.kind {
        Kind::Video => {
            let found = services.player.as_ref().and_then(|p| p.probe(&item.path).ok());
            let poster = services.player.as_ref().and_then(|p| p.frame_at(&item.path, 0.0, POSTER_WIDTH).ok());
            let dims = found.as_ref().and_then(|f| f.dimensions).or_else(|| poster.as_ref().map(|p| p.size));
            Appearance::Ready { ratio: ratio(dims), poster, seconds: found.and_then(|f| f.seconds) }
        }
        _ => Appearance::Ready { ratio: ratio(facts.dimensions), poster: None, seconds: None },
    }
}

/// How much of an unknown file is read to tell text from binary.
const SNIFF: u64 = 8 * 1024;

/// What the preview says when no video decoder is installed.
pub const NO_PLAYER: &str = "Video and audio preview need ffmpeg, which isn't installed. Open it in your default app instead.";

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

    use super::*;

    #[derive(Default)]
    struct Fake {
        opened: Mutex<Vec<PathBuf>>,
    }

    impl Desktop for Fake {
        fn open(&self, path: &Path) -> Result<(), DesktopError> {
            self.opened.lock().expect("lock").push(path.to_path_buf());
            Ok(())
        }

        fn reveal(&self, _: &Path) -> Result<(), DesktopError> {
            Ok(())
        }
    }

    #[test]
    fn programs_never_reach_the_desktop() {
        let fake = Fake::default();
        let program = Item::new(Arc::<Path>::from(Path::new("setup.exe")), Some(0o644));
        let font = Item::new(Arc::<Path>::from(Path::new("a.fig")), Some(0o644));
        assert_eq!(open(&fake, &program), Err(DesktopError::Program));
        assert!(open(&fake, &font).is_ok());
        assert_eq!(fake.opened.lock().expect("lock").len(), 1);
    }
}
