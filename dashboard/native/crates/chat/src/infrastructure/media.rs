//! The preview's adapters: the disk ([`DiskFiles`]), the system's apps ([`SystemDesktop`]),
//! video and audio through `ffmpeg` and `ffprobe` when they are installed ([`FfmpegPlayer`]),
//! and PDF pages through the pdfium shared library when it can be found ([`PdfiumPages`]).
//!
//! Nothing here is linked: a missing tool or library is an [`MediaError::Unavailable`] with the
//! line to show, and the kind falls back to Open in default app. Every call blocks: run them
//! on the background executor.

use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

use pdfium_render::prelude::*;

use crate::application::media::{Desktop, DesktopError, Files, MediaError, MediaPlayer, PageRenderer, Picture, PictureFormat};
use crate::domain::attachment::Bytes;
use crate::domain::media::{extension, kind_of, Facts, Kind};

/// How many bytes of a picture are read to find its dimensions.
const HEAD: usize = 64 * 1024;

fn io_error(e: &std::io::Error) -> MediaError {
    if e.kind() == ErrorKind::NotFound {
        MediaError::Missing
    } else {
        MediaError::Unreadable
    }
}

/// Reads files from the local disk.
#[derive(Clone, Copy, Debug, Default)]
pub struct DiskFiles;

impl Files for DiskFiles {
    fn inspect(&self, path: &Path) -> Result<(Facts, Option<u32>), MediaError> {
        let meta = std::fs::metadata(path).map_err(|e| io_error(&e))?;
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut facts = Facts { size: Some(Bytes(meta.len())), format: format_name(&name), ..Facts::default() };
        match kind_of(&name, None) {
            Kind::Image => {
                let mut head = Vec::new();
                File::open(path).map_err(|e| io_error(&e))?.take(HEAD as u64).read_to_end(&mut head).map_err(|e| io_error(&e))?;
                facts.dimensions = dimensions(&head);
            }
            Kind::Code | Kind::Markdown => {
                let (text, _) = self.read_text(path, crate::domain::media::EXCERPT_OVER).unwrap_or_default();
                facts.lines = u32::try_from(text.lines().count().max(1)).ok();
            }
            _ => {}
        }
        Ok((facts, mode_bits(&meta)))
    }

    fn read_text(&self, path: &Path, limit: u64) -> Result<(String, u64), MediaError> {
        let size = std::fs::metadata(path).map_err(|e| io_error(&e))?.len();
        let mut bytes = Vec::new();
        File::open(path).map_err(|e| io_error(&e))?.take(limit).read_to_end(&mut bytes).map_err(|e| io_error(&e))?;
        if bytes.contains(&0) {
            return Err(MediaError::Unreadable);
        }
        Ok((String::from_utf8_lossy(&bytes).into_owned(), size))
    }
}

#[cfg(unix)]
fn mode_bits(meta: &std::fs::Metadata) -> Option<u32> {
    use std::os::unix::fs::PermissionsExt;
    Some(meta.permissions().mode())
}

#[cfg(not(unix))]
fn mode_bits(_: &std::fs::Metadata) -> Option<u32> {
    None
}

/// The format's name in the bar: "PNG", "WebM", "Figma file" for a few; the extension in
/// capitals otherwise.
fn format_name(name: &str) -> Option<std::sync::Arc<str>> {
    let ext = extension(name)?;
    let known = match ext.as_str() {
        "webm" => "WebM",
        "mp4" => "MP4",
        "mov" => "QuickTime",
        "fig" => "Figma file",
        "md" | "markdown" => "Markdown",
        "m4a" => "M4A",
        "jpg" | "jpeg" => "JPEG",
        _ => return Some(ext.to_ascii_uppercase().into()),
    };
    Some(known.into())
}

/// The width and height of a PNG, GIF, JPEG, WebP or BMP, from its first bytes.
pub fn dimensions(head: &[u8]) -> Option<(u32, u32)> {
    let be32 = |at: usize| head.get(at..at + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    let le16 = |at: usize| head.get(at..at + 2).map(|b| u32::from(u16::from_le_bytes([b[0], b[1]])));
    let le24 = |at: usize| head.get(at..at + 3).map(|b| u32::from(b[0]) | u32::from(b[1]) << 8 | u32::from(b[2]) << 16);
    if head.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some((be32(16)?, be32(20)?));
    }
    if head.starts_with(b"GIF8") {
        return Some((le16(6)?, le16(8)?));
    }
    if head.starts_with(b"BM") {
        let le32 = |at: usize| head.get(at..at + 4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]).unsigned_abs());
        return Some((le32(18)?, le32(22)?));
    }
    if head.starts_with(b"RIFF") && head.get(8..12) == Some(b"WEBP") {
        return match head.get(12..16)? {
            b"VP8X" => Some((le24(24)? + 1, le24(27)? + 1)),
            b"VP8L" => {
                let bits = u32::from_le_bytes([*head.get(21)?, *head.get(22)?, *head.get(23)?, *head.get(24)?]);
                Some(((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1))
            }
            b"VP8 " => Some((le16(26)? & 0x3fff, le16(28)? & 0x3fff)),
            _ => None,
        };
    }
    if head.starts_with(&[0xff, 0xd8]) {
        let mut at = 2;
        while at + 9 < head.len() {
            if head[at] != 0xff {
                at += 1;
                continue;
            }
            let marker = head[at + 1];
            let len = usize::from(u16::from_be_bytes([head[at + 2], head[at + 3]]));
            if (0xc0..=0xcf).contains(&marker) && !matches!(marker, 0xc4 | 0xc8 | 0xcc) {
                return Some((u32::from(u16::from_be_bytes([head[at + 7], head[at + 8]])), u32::from(u16::from_be_bytes([head[at + 5], head[at + 6]]))));
            }
            at += 2 + len.max(2);
        }
    }
    None
}

/// Opens files in the default app and reveals them in the file manager, through the system's
/// own commands (`open`, `xdg-open`, `explorer`).
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemDesktop;

impl SystemDesktop {
    fn run(command: &mut Command) -> Result<(), DesktopError> {
        let mut child = command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|_| DesktopError::Failed)?;
        // Reaped off the UI thread, so a finished opener leaves no zombie behind.
        std::thread::spawn(move || child.wait());
        Ok(())
    }
}

impl Desktop for SystemDesktop {
    fn open(&self, path: &Path) -> Result<(), DesktopError> {
        if cfg!(target_os = "macos") {
            Self::run(Command::new("open").arg(path))
        } else if cfg!(target_os = "windows") {
            // Explorer opens a file with its default app; `cmd /C start` would read `&` or `^`
            // in a file name as shell syntax.
            Self::run(Command::new("explorer").arg(path))
        } else {
            Self::run(Command::new("xdg-open").arg(path))
        }
    }

    fn reveal(&self, path: &Path) -> Result<(), DesktopError> {
        if cfg!(target_os = "macos") {
            Self::run(Command::new("open").arg("-R").arg(path))
        } else if cfg!(target_os = "windows") {
            let mut select = std::ffi::OsString::from("/select,");
            select.push(path);
            Self::run(Command::new("explorer").arg(select))
        } else {
            Self::run(Command::new("xdg-open").arg(path.parent().unwrap_or(path)))
        }
    }
}

/// Decodes video and audio with `ffmpeg` and `ffprobe` when they are installed: a frame is one
/// `ffmpeg` run, so playback shows as many frames a second as the machine decodes.
#[derive(Clone, Debug)]
pub struct FfmpegPlayer {
    ffmpeg: PathBuf,
    ffprobe: PathBuf,
}

impl FfmpegPlayer {
    /// The player, when `ffmpeg` and `ffprobe` are on the path.
    pub fn find() -> Option<Self> {
        Some(Self { ffmpeg: on_path("ffmpeg")?, ffprobe: on_path("ffprobe")? })
    }

    fn output(&self, tool: &Path, args: &[&std::ffi::OsStr]) -> Result<Vec<u8>, MediaError> {
        let out = Command::new(tool).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().map_err(|_| MediaError::Unreadable)?;
        if out.status.success() {
            Ok(out.stdout)
        } else {
            Err(MediaError::Unreadable)
        }
    }
}

fn on_path(tool: &str) -> Option<PathBuf> {
    let name = if cfg!(windows) { format!("{tool}.exe") } else { tool.to_owned() };
    std::env::split_paths(&std::env::var_os("PATH")?).map(|dir| dir.join(&name)).find(|p| p.is_file())
}

impl MediaPlayer for FfmpegPlayer {
    fn probe(&self, path: &Path) -> Result<Facts, MediaError> {
        use std::ffi::OsStr;
        let a: [&OsStr; 9] = ["-v".as_ref(), "error".as_ref(), "-show_entries".as_ref(), "stream=width,height:format=duration".as_ref(), "-of".as_ref(), "default=nw=1".as_ref(), "-select_streams".as_ref(), "v:0".as_ref(), path.as_os_str()];
        let text = String::from_utf8_lossy(&self.output(&self.ffprobe, &a)?).into_owned();
        let value = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('=')).and_then(|v| v.trim().parse::<f32>().ok());
        let (w, h) = (value("width"), value("height"));
        let seconds = value("duration").or_else(|| {
            // An audio file has no video stream: ask for the format alone.
            let a: [&OsStr; 7] = ["-v".as_ref(), "error".as_ref(), "-show_entries".as_ref(), "format=duration".as_ref(), "-of".as_ref(), "default=nw=1:nk=1".as_ref(), path.as_os_str()];
            String::from_utf8_lossy(&self.output(&self.ffprobe, &a).ok()?).trim().parse().ok()
        });
        Ok(Facts { seconds, dimensions: w.zip(h).map(|(w, h)| (w as u32, h as u32)), ..Facts::default() })
    }

    fn frame_at(&self, path: &Path, seconds: f32, width: u32) -> Result<Picture, MediaError> {
        use std::ffi::OsStr;
        let at = format!("{seconds:.2}");
        let scale = format!("scale={width}:-2");
        let a: [&OsStr; 16] = [
            "-v".as_ref(), "error".as_ref(), "-ss".as_ref(), at.as_ref(), "-i".as_ref(), path.as_os_str(), "-frames:v".as_ref(), "1".as_ref(), "-vf".as_ref(), scale.as_ref(),
            "-f".as_ref(), "image2pipe".as_ref(), "-vcodec".as_ref(), "png".as_ref(), "-".as_ref(), "-y".as_ref(),
        ];
        let bytes = self.output(&self.ffmpeg, &a)?;
        let size = dimensions(&bytes).ok_or(MediaError::Unreadable)?;
        Ok(Picture { bytes, format: PictureFormat::Png, size })
    }

    fn peaks(&self, path: &Path, count: usize) -> Result<Vec<f32>, MediaError> {
        use std::ffi::OsStr;
        let a: [&OsStr; 14] = ["-v".as_ref(), "error".as_ref(), "-i".as_ref(), path.as_os_str(), "-ac".as_ref(), "1".as_ref(), "-ar".as_ref(), "4000".as_ref(), "-f".as_ref(), "s16le".as_ref(), "-acodec".as_ref(), "pcm_s16le".as_ref(), "-".as_ref(), "-y".as_ref()];
        let raw = self.output(&self.ffmpeg, &a)?;
        let samples: Vec<i16> = raw.as_chunks::<2>().0.iter().map(|c| i16::from_le_bytes(*c)).collect();
        if samples.is_empty() || count == 0 {
            return Err(MediaError::Unreadable);
        }
        let per = samples.len().div_ceil(count);
        let peaks: Vec<f32> = samples.chunks(per).map(|c| c.iter().map(|s| f32::from(s.unsigned_abs())).fold(0.0, f32::max) / 32768.0).collect();
        let top = peaks.iter().copied().fold(0.0, f32::max).max(f32::EPSILON);
        Ok(peaks.into_iter().map(|p| p / top).collect())
    }
}

/// The preview's ports on this computer: the disk, the system's apps, `ffmpeg` when installed
/// and pdfium when it can be found.
pub fn system_services() -> crate::application::media::Services {
    use std::sync::Arc;
    crate::application::media::Services {
        files: Arc::new(DiskFiles),
        player: FfmpegPlayer::find().map(|p| Arc::new(p) as Arc<dyn MediaPlayer>),
        pages: Arc::new(PdfiumPages::default()),
        desktop: Arc::new(SystemDesktop),
    }
}

/// Renders PDF pages with pdfium, loaded at run time. The library is looked for next to the
/// app, in `PDFIUM_DYNAMIC_LIB_PATH`, then in the system's library paths.
pub struct PdfiumPages {
    pdfium: Mutex<Option<Result<Pdfium, String>>>,
}

/// What the preview says when pdfium isn't there.
pub const NO_PDFIUM: &str = "PDF preview needs the pdfium library (libpdfium), which isn't installed. Open it in your default app instead.";

impl Default for PdfiumPages {
    fn default() -> Self {
        Self { pdfium: Mutex::new(None) }
    }
}

impl PdfiumPages {
    fn bind() -> Result<Pdfium, String> {
        let mut places: Vec<PathBuf> = Vec::new();
        if let Some(dir) = std::env::var_os("PDFIUM_DYNAMIC_LIB_PATH") {
            places.push(PathBuf::from(dir));
        }
        if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
            places.push(dir);
        }
        places.push(PathBuf::from("./"));
        let bindings = places
            .iter()
            .find_map(|dir| Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(dir)).ok())
            .or_else(|| Pdfium::bind_to_system_library().ok())
            .ok_or_else(|| NO_PDFIUM.to_owned())?;
        Ok(Pdfium::new(bindings))
    }

    fn with<T>(&self, work: impl FnOnce(&Pdfium) -> Result<T, MediaError>) -> Result<T, MediaError> {
        let mut slot = self.pdfium.lock().map_err(|_| MediaError::Unreadable)?;
        match slot.get_or_insert_with(Self::bind) {
            Ok(pdfium) => work(pdfium),
            Err(line) => Err(MediaError::Unavailable(line.clone())),
        }
    }
}

impl PageRenderer for PdfiumPages {
    fn pages(&self, path: &Path) -> Result<u32, MediaError> {
        self.with(|pdfium| {
            let doc = pdfium.load_pdf_from_file(path, None).map_err(|_| MediaError::Unreadable)?;
            u32::try_from(doc.pages().len()).map_err(|_| MediaError::Unreadable)
        })
    }

    fn render(&self, path: &Path, page: u32, width: u32) -> Result<Picture, MediaError> {
        self.with(|pdfium| {
            let doc = pdfium.load_pdf_from_file(path, None).map_err(|_| MediaError::Unreadable)?;
            let index = i32::try_from(page).map_err(|_| MediaError::Unreadable)?;
            let page = doc.pages().get(index).map_err(|_| MediaError::Unreadable)?;
            let config = PdfRenderConfig::new().set_target_width(i32::try_from(width).unwrap_or(600));
            let bitmap = page.render_with_config(&config).map_err(|_| MediaError::Unreadable)?;
            let (w, h) = (u32::try_from(bitmap.width()).map_err(|_| MediaError::Unreadable)?, u32::try_from(bitmap.height()).map_err(|_| MediaError::Unreadable)?);
            Ok(Picture { bytes: bmp(w, h, &bitmap.as_raw_bytes()), format: PictureFormat::Bmp, size: (w, h) })
        })
    }

    fn text(&self, path: &Path) -> Result<String, MediaError> {
        self.with(|pdfium| Ok(Self::all_text(&pdfium.load_pdf_from_file(path, None).map_err(|_| MediaError::Unreadable)?)))
    }
}

impl PdfiumPages {
    fn all_text(doc: &PdfDocument<'_>) -> String {
        doc.pages().iter().filter_map(|page| page.text().ok().map(|t| t.all())).collect::<Vec<_>>().join("\n\n")
    }
}

/// A 32-bit BMP of `bgra` pixels, `w` by `h` (rows top to bottom): what GPUI draws without a
/// PNG encoder in between.
pub fn bmp(w: u32, h: u32, bgra: &[u8]) -> Vec<u8> {
    let pixels = u32::try_from(bgra.len()).unwrap_or(0);
    let mut out = Vec::with_capacity(bgra.len() + 54);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(54 + pixels).to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&w.to_le_bytes());
    // A negative height is a top-down bitmap.
    out.extend_from_slice(&(-i64::from(h)).to_le_bytes()[..4]);
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&pixels.to_le_bytes());
    out.extend_from_slice(&[0; 16]);
    out.extend_from_slice(bgra);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picture_headers_give_their_dimensions() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend_from_slice(&1440u32.to_be_bytes());
        png.extend_from_slice(&900u32.to_be_bytes());
        assert_eq!(dimensions(&png), Some((1440, 900)));
        let mut gif = b"GIF89a".to_vec();
        gif.extend_from_slice(&[0x40, 0x01, 0xc8, 0x00]);
        assert_eq!(dimensions(&gif), Some((320, 200)));
        let jpeg = [0xff, 0xd8, 0xff, 0xc0, 0, 17, 8, 0x03, 0x84, 0x05, 0xa0, 3, 1, 0x22, 0, 2, 0x11, 1];
        assert_eq!(dimensions(&jpeg), Some((1440, 900)));
        assert_eq!(dimensions(b"not a picture"), None);
    }

    #[test]
    fn a_bmp_is_top_down_and_sized() {
        let out = bmp(2, 1, &[1, 2, 3, 255, 4, 5, 6, 255]);
        assert_eq!(&out[..2], b"BM");
        assert_eq!(out.len(), 54 + 8);
        assert_eq!(dimensions(&out), Some((2, 1)));
    }

    #[test]
    fn text_files_are_read_and_binaries_refused() {
        let dir = std::env::temp_dir().join(format!("fb-media-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let css = dir.join("a.css");
        std::fs::write(&css, "a { b: c }\nd {}\n").expect("write");
        let bin = dir.join("b.bin");
        std::fs::write(&bin, [0, 1, 2]).expect("write");
        let (facts, _) = DiskFiles.inspect(&css).expect("inspect");
        assert_eq!((facts.lines, facts.size), (Some(2), Some(Bytes(16))));
        assert_eq!(DiskFiles.read_text(&bin, 100), Err(MediaError::Unreadable));
        assert_eq!(DiskFiles.inspect(&dir.join("gone")).map(|_| ()), Err(MediaError::Missing));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
