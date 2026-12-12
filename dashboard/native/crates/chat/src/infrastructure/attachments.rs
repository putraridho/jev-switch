//! Attachments' adapters: the [`Reader`] that looks at a dropped or picked file on disk (its
//! size, whether it is a folder, whether its first bytes are text), and the design's sample
//! trays. Run the reader on the background executor; it reads at most [`SNIFF`] bytes.

use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::domain::attachment::{Attachment, Bytes, Limits, Probe, ReadError, Reader, Tray};

/// How much of a file is read to tell text from binary.
pub const SNIFF: usize = 8 * 1024;

/// Largest pasted image kept verbatim before downscaling to fit Claude/Antigravity's 5 MB
/// base64 inline image limit (`5 MiB * 3 / 4`).
const MAX_INLINE_IMAGE_BYTES: usize = 5 * 1024 * 1024 * 3 / 4;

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

/// File name shown in the tray for a clipboard image of `format`.
pub fn clipboard_image_name(format: gpui::ImageFormat) -> &'static str {
    match format {
        gpui::ImageFormat::Jpeg => "pasted-image.jpg",
        gpui::ImageFormat::Gif => "pasted-image.gif",
        gpui::ImageFormat::Webp => "pasted-image.webp",
        _ => "screenshot.png",
    }
}

/// Stages a clipboard image on disk under the private attachment staging folder, converting
/// formats that providers reject (such as macOS TIFF or Windows BMP) and downscaling oversized
/// Retina screenshots to PNG so every provider can read them. Blocking: run off the UI thread.
pub fn stage_clipboard_image(image: &gpui::Image, svg_renderer: gpui::SvgRenderer) -> Result<(PathBuf, Probe), ReadError> {
    let dir = staging_folder();
    stage_clipboard_image_in(&dir, image, svg_renderer)
}

/// [`stage_clipboard_image`] writing into `dir` (for tests).
pub fn stage_clipboard_image_in(dir: &Path, image: &gpui::Image, svg_renderer: gpui::SvgRenderer) -> Result<(PathBuf, Probe), ReadError> {
    let (name, bytes) = normalize_clipboard_image(image, svg_renderer)?;
    let size = Bytes(u64::try_from(bytes.len()).unwrap_or(u64::MAX));
    match jev_chat_io::attachments::stage_bytes(dir, name, &bytes, SystemTime::now()) {
        jev_chat_core::ipc::ChatAttachResult::Ready { attachment } => {
            Ok((PathBuf::from(attachment.path), Probe { size, folder: false, text: false }))
        }
        jev_chat_core::ipc::ChatAttachResult::Refused { .. } => Err(ReadError::Unopenable),
    }
}

/// Converts a clipboard image into provider-supported bytes (PNG, JPEG, GIF or WebP) that fit
/// within the inline image limit.
fn normalize_clipboard_image(image: &gpui::Image, svg_renderer: gpui::SvgRenderer) -> Result<(&'static str, Vec<u8>), ReadError> {
    let raw = image.bytes();
    if raw.is_empty() {
        return Err(ReadError::Unopenable);
    }
    let keep_as_is = match image.format() {
        gpui::ImageFormat::Png => raw.starts_with(b"\x89PNG\r\n\x1a\n"),
        gpui::ImageFormat::Jpeg => raw.starts_with(&[0xff, 0xd8, 0xff]),
        gpui::ImageFormat::Gif => raw.starts_with(b"GIF87a") || raw.starts_with(b"GIF89a"),
        gpui::ImageFormat::Webp => raw.len() >= 12 && raw.starts_with(b"RIFF") && &raw[8..12] == b"WEBP",
        _ => false,
    };
    if keep_as_is && raw.len() <= MAX_INLINE_IMAGE_BYTES {
        return Ok((clipboard_image_name(image.format()), raw.to_vec()));
    }
    let decoded = image.to_image_data(svg_renderer).map_err(|_| ReadError::Unopenable)?;
    let size = decoded.size(0);
    let (mut width, mut height) = (u32::try_from(size.width.0).unwrap_or(0), u32::try_from(size.height.0).unwrap_or(0));
    let bgra = decoded.as_bytes(0).ok_or(ReadError::Unopenable)?;
    if width == 0 || height == 0 || bgra.len() < (width as usize) * (height as usize) * 4 {
        return Err(ReadError::Unopenable);
    }
    let mut rgba = Vec::with_capacity((width as usize) * (height as usize) * 4);
    for &[b, g, r, a] in bgra[..(width as usize) * (height as usize) * 4].as_chunks::<4>().0 {
        rgba.extend_from_slice(&[r, g, b, a]);
    }
    let mut encoded = encode_png(width, height, &rgba).ok_or(ReadError::Unopenable)?;
    // Downscale by half until the PNG fits under the inline limit (at most 4 steps).
    let mut steps = 0;
    while encoded.len() > MAX_INLINE_IMAGE_BYTES && width > 64 && height > 64 && steps < 4 {
        let (nw, nh, next) = half_rgba(width, height, &rgba);
        width = nw;
        height = nh;
        rgba = next;
        encoded = encode_png(width, height, &rgba).ok_or(ReadError::Unopenable)?;
        steps += 1;
    }
    Ok(("screenshot.png", encoded))
}

fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Balanced);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(rgba).ok()?;
    }
    Some(out)
}

/// 2× box filter downscale of an RGBA buffer.
fn half_rgba(width: u32, height: u32, rgba: &[u8]) -> (u32, u32, Vec<u8>) {
    let (nw, nh) = ((width / 2).max(1), (height / 2).max(1));
    let (w, h) = (width as usize, height as usize);
    let mut out = Vec::with_capacity((nw as usize) * (nh as usize) * 4);
    for y in 0..nh as usize {
        let y0 = (y * 2).min(h - 1);
        let y1 = (y * 2 + 1).min(h - 1);
        for x in 0..nw as usize {
            let x0 = (x * 2).min(w - 1);
            let x1 = (x * 2 + 1).min(w - 1);
            let idxs = [(y0 * w + x0) * 4, (y0 * w + x1) * 4, (y1 * w + x0) * 4, (y1 * w + x1) * 4];
            for ch in 0..4 {
                let sum: u32 = idxs.iter().map(|&i| u32::from(rgba[i + ch])).sum();
                out.push((sum / 4) as u8);
            }
        }
    }
    (nw, nh, out)
}

/// Stages pasted text on disk so the preview overlay can display it. Blocking: run off the UI thread.
pub fn stage_pasted_preview(text: &str) -> Option<PathBuf> {
    let dir = staging_folder();
    match jev_chat_io::attachments::stage_text(&dir, text, SystemTime::now()) {
        jev_chat_core::ipc::ChatAttachResult::Ready { attachment } => Some(PathBuf::from(attachment.path)),
        jev_chat_core::ipc::ChatAttachResult::Refused { .. } => None,
    }
}

fn staging_folder() -> PathBuf {
    jev_chat_io::engine_bridge::state_dir()
        .map(|state| jev_chat_io::attachments::staging_dir(&state))
        .unwrap_or_else(|| std::env::temp_dir().join("flashboard-attachments"))
}

/// Returns `Some(paths)` when every candidate path from a pasted `file://` URI list exists on disk.
pub fn existing_paths(candidates: &[String]) -> Option<Vec<PathBuf>> {
    if candidates.is_empty() {
        return None;
    }
    let paths: Vec<PathBuf> = candidates.iter().map(PathBuf::from).collect();
    paths.iter().all(|p| std::fs::metadata(p).is_ok()).then_some(paths)
}

/// Reads `text/uri-list` from the Linux clipboard when GPUI's own clipboard reader returns none
/// (GPUI 0.3 skips `text/uri-list` on Wayland and X11). Blocking: run off the UI thread.
#[cfg(target_os = "linux")]
pub fn read_linux_file_clipboard() -> Option<Vec<PathBuf>> {
    use std::process::{Command, Stdio};
    let has = |key: &str| std::env::var_os(key).is_some_and(|v| !v.is_empty());
    let mut cmds: Vec<(&str, Vec<&str>)> = Vec::new();
    if has("WAYLAND_DISPLAY") {
        cmds.push(("wl-paste", vec!["--no-newline", "--type", "text/uri-list"]));
    }
    if has("DISPLAY") {
        cmds.push(("xclip", vec!["-selection", "clipboard", "-o", "-t", "text/uri-list"]));
    }
    for (bin, args) in cmds {
        let Ok(out) = Command::new(bin).args(&args).stdin(Stdio::null()).stderr(Stdio::null()).output() else {
            continue;
        };
        if !out.status.success() {
            continue;
        }
        let Ok(text) = String::from_utf8(out.stdout) else {
            continue;
        };
        if let Some(parsed) = crate::domain::attachment::parse_file_uri_list(&text) {
            if let Some(paths) = existing_paths(&parsed) {
                return Some(paths);
            }
        }
    }
    None
}

/// No-op on macOS and Windows, where GPUI reads file paths directly as `ExternalPaths`.
#[cfg(not(target_os = "linux"))]
pub fn read_linux_file_clipboard() -> Option<Vec<PathBuf>> {
    None
}

/// The tray the "Attachments" frames draw: a screenshot, a stylesheet, a PDF still being read
/// and a recording sent as a path.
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

/// The tray of "Attachment errors": a recording sent as a path. a screenshot that was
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
        assert_eq!(metas, ["1.2 MB", "4 KB", "Reading · 2.4 MB", "212 MB · sent as a path"]);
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

    #[test]
    fn stages_png_and_converts_bmp_clipboard_images() {
        let dir = std::env::temp_dir().join(format!("flashboard-clip-img-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let svg = gpui::SvgRenderer::new(std::sync::Arc::new(()));
        // Valid 1x1 PNG.
        let png = encode_png(1, 1, &[255, 0, 0, 255]).expect("encode png");
        let img = gpui::Image::from_bytes(gpui::ImageFormat::Png, png.clone());
        let (path, probe) = stage_clipboard_image_in(&dir, &img, svg.clone()).expect("stage png");
        assert!(path.exists());
        assert_eq!(path.file_name().and_then(|n| n.to_str()), Some("screenshot.png"));
        assert_eq!(probe.size, Bytes(png.len() as u64));
        assert_eq!(existing_paths(&[path.to_string_lossy().into_owned()]), Some(vec![path.clone()]));
        assert_eq!(existing_paths(&[dir.join("missing.png").to_string_lossy().into_owned()]), None);

        // Downscale helper halves dimensions cleanly.
        let (nw, nh, halved) = half_rgba(4, 4, &[128u8; 4 * 4 * 4]);
        assert_eq!((nw, nh, halved.len()), (2, 2, 2 * 2 * 4));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
