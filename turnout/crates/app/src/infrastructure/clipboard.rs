//! Clipboard file-path and image helpers for Turnout's composer paste flow.

use std::path::PathBuf;

use gpui::{ClipboardEntry, ClipboardItem};
use turnout_conversation::domain::{attach_kind_for_name, parse_file_uri_list, parse_pasted_paths, AttachKind};

/// Decoded clipboard payload in priority order for Turnout's composer paste flow.
#[derive(Debug)]
pub enum ClipboardPaste {
    /// One or more filesystem paths (`ExternalPaths` or an existing `file://` URI list).
    Paths(Vec<PathBuf>),
    /// One or more clipboard images (screenshots or copied pictures).
    Images(Vec<gpui::Image>),
    /// Plain text to stage as `"Pasted text"` (when long) or insert inline.
    Text(String),
}

/// Classifies a GPUI [`ClipboardItem`] in priority order: copied files (`ExternalPaths`) take
/// precedence over the filename string macOS Finder also puts on the pasteboard, followed by
/// clipboard images, existing `file://` URI lists, existing pasted filesystem paths (always for
/// images, or any existing file when `draft_empty` is true), and plain text.
pub fn classify_clipboard_item(item: &ClipboardItem, draft_empty: bool) -> Option<ClipboardPaste> {
    let paths: Vec<PathBuf> = item
        .entries()
        .iter()
        .filter_map(|entry| match entry {
            ClipboardEntry::ExternalPaths(paths) => Some(paths.paths().to_vec()),
            _ => None,
        })
        .flatten()
        .collect();
    if !paths.is_empty() {
        return Some(ClipboardPaste::Paths(paths));
    }
    let images: Vec<gpui::Image> = item
        .entries()
        .iter()
        .filter_map(|entry| match entry {
            ClipboardEntry::Image(image) => Some(image.clone()),
            _ => None,
        })
        .collect();
    if !images.is_empty() {
        return Some(ClipboardPaste::Images(images));
    }
    let text = item.entries().iter().find_map(|entry| match entry {
        ClipboardEntry::String(s) => Some(s.text.as_str()),
        _ => None,
    })?;
    if let Some(candidates) = parse_file_uri_list(text) {
        if let Some(paths) = existing_paths(&candidates) {
            return Some(ClipboardPaste::Paths(paths));
        }
    }
    if let Some(candidates) = parse_pasted_paths(text) {
        if let Some(paths) = existing_paths(&candidates) {
            let all_images = paths.iter().all(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|name| attach_kind_for_name(name, false, false, false) == AttachKind::Image)
            });
            if all_images || draft_empty {
                return Some(ClipboardPaste::Paths(paths));
            }
        }
    }
    Some(ClipboardPaste::Text(text.to_owned()))
}

/// Largest pasted image kept verbatim before downscaling to fit inline image limits (`5 MiB * 3 / 4`).
const MAX_INLINE_IMAGE_BYTES: usize = 5 * 1024 * 1024 * 3 / 4;

/// File name shown in the composer for a clipboard image of `format`.
pub fn clipboard_image_name(format: gpui::ImageFormat) -> &'static str {
    match format {
        gpui::ImageFormat::Jpeg => "pasted-image.jpg",
        gpui::ImageFormat::Gif => "pasted-image.gif",
        gpui::ImageFormat::Webp => "pasted-image.webp",
        _ => "screenshot.png",
    }
}

/// Converts a clipboard image into provider-supported bytes (PNG, JPEG, GIF or WebP) that fit
/// within the inline image limit, converting macOS TIFF / Windows BMP and downscaling oversized
/// Retina screenshots to PNG. Blocking: run off the UI thread.
pub fn normalize_clipboard_image(
    image: &gpui::Image,
    svg_renderer: gpui::SvgRenderer,
) -> Option<(&'static str, Vec<u8>)> {
    let raw = image.bytes();
    if raw.is_empty() {
        return None;
    }
    let keep_as_is = match image.format() {
        gpui::ImageFormat::Png => raw.starts_with(b"\x89PNG\r\n\x1a\n"),
        gpui::ImageFormat::Jpeg => raw.starts_with(&[0xff, 0xd8, 0xff]),
        gpui::ImageFormat::Gif => raw.starts_with(b"GIF87a") || raw.starts_with(b"GIF89a"),
        gpui::ImageFormat::Webp => raw.len() >= 12 && raw.starts_with(b"RIFF") && &raw[8..12] == b"WEBP",
        _ => false,
    };
    if keep_as_is && raw.len() <= MAX_INLINE_IMAGE_BYTES {
        return Some((clipboard_image_name(image.format()), raw.to_vec()));
    }
    let decoded = image.to_image_data(svg_renderer).ok()?;
    let size = decoded.size(0);
    let (mut width, mut height) = (
        u32::try_from(size.width.0).unwrap_or(0),
        u32::try_from(size.height.0).unwrap_or(0),
    );
    let bgra = decoded.as_bytes(0)?;
    let expected = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
    if width == 0 || height == 0 || bgra.len() < expected {
        return None;
    }
    let mut rgba = Vec::with_capacity(expected);
    for &[b, g, r, a] in bgra[..expected].as_chunks::<4>().0 {
        rgba.extend_from_slice(&[r, g, b, a]);
    }
    let mut encoded = encode_png(width, height, &rgba)?;
    let mut steps = 0;
    while encoded.len() > MAX_INLINE_IMAGE_BYTES && width > 64 && height > 64 && steps < 4 {
        let (nw, nh, next) = half_rgba(width, height, &rgba);
        width = nw;
        height = nh;
        rgba = next;
        encoded = encode_png(width, height, &rgba)?;
        steps += 1;
    }
    Some(("screenshot.png", encoded))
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
            let idxs = [
                (y0 * w + x0) * 4,
                (y0 * w + x1) * 4,
                (y1 * w + x0) * 4,
                (y1 * w + x1) * 4,
            ];
            for ch in 0..4 {
                let sum: u32 = idxs.iter().map(|&i| u32::from(rgba[i + ch])).sum();
                out.push((sum / 4) as u8);
            }
        }
    }
    (nw, nh, out)
}

/// Returns `Some(paths)` when every candidate path exists on disk.
pub fn existing_paths(candidates: &[String]) -> Option<Vec<PathBuf>> {
    if candidates.is_empty() {
        return None;
    }
    let paths: Vec<PathBuf> = candidates.iter().map(PathBuf::from).collect();
    paths.iter().all(|p| std::fs::metadata(p).is_ok()).then_some(paths)
}

/// Reads copied file paths from the OS clipboard when GPUI's own clipboard reader returns `None`
/// (Wayland/X11 `text/uri-list` or macOS `public.file-url`-only items). Blocking: run off the UI thread.
#[cfg(target_os = "linux")]
pub fn read_os_file_clipboard() -> Option<Vec<PathBuf>> {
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
        let Ok(out) = Command::new(bin)
            .args(&args)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
        else {
            continue;
        };
        if !out.status.success() {
            continue;
        }
        let Ok(text) = String::from_utf8(out.stdout) else {
            continue;
        };
        if let Some(parsed) = turnout_conversation::domain::parse_file_uri_list(&text) {
            if let Some(paths) = existing_paths(&parsed) {
                return Some(paths);
            }
        }
    }
    None
}

/// Reads a `public.file-url` (`«class furl»`) clipboard entry on macOS when GPUI's pasteboard
/// reader returns `None`. Blocking: run off the UI thread.
#[cfg(target_os = "macos")]
pub fn read_os_file_clipboard() -> Option<Vec<PathBuf>> {
    use std::process::{Command, Stdio};
    let out = Command::new("osascript")
        .args(["-e", "POSIX path of (the clipboard as «class furl»)"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let raw = String::from_utf8(out.stdout).ok()?.trim().to_owned();
    if raw.is_empty() {
        return None;
    }
    existing_paths(&[raw])
}

/// No-op on Windows, where GPUI reads copied files directly as `ExternalPaths`.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn read_os_file_clipboard() -> Option<Vec<PathBuf>> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_paths_requires_all_candidates_to_exist() {
        let dir = std::env::temp_dir();
        let existing = dir.to_string_lossy().into_owned();
        assert_eq!(existing_paths(std::slice::from_ref(&existing)), Some(vec![dir]));
        assert_eq!(existing_paths(&[existing, "/definitely-nonexistent-turnout-path-xyz".into()]), None);
        assert_eq!(existing_paths(&[]), None);
    }

    #[test]
    fn clipboard_image_name_maps_formats() {
        assert_eq!(clipboard_image_name(gpui::ImageFormat::Png), "screenshot.png");
        assert_eq!(clipboard_image_name(gpui::ImageFormat::Jpeg), "pasted-image.jpg");
        assert_eq!(clipboard_image_name(gpui::ImageFormat::Gif), "pasted-image.gif");
        assert_eq!(clipboard_image_name(gpui::ImageFormat::Webp), "pasted-image.webp");
        assert_eq!(clipboard_image_name(gpui::ImageFormat::Tiff), "screenshot.png");
    }

    #[test]
    fn normalize_keeps_valid_png_and_rejects_empty_bytes() {
        let svg = gpui::SvgRenderer::new(std::sync::Arc::new(()));
        let empty = gpui::Image::from_bytes(gpui::ImageFormat::Png, Vec::new());
        assert!(normalize_clipboard_image(&empty, svg.clone()).is_none());

        let png_bytes = encode_png(2, 2, &[255; 16]).expect("encode 2x2 png");
        let img = gpui::Image::from_bytes(gpui::ImageFormat::Png, png_bytes.clone());
        let (name, out) = normalize_clipboard_image(&img, svg).expect("normalize png");
        assert_eq!(name, "screenshot.png");
        assert_eq!(out, png_bytes);
    }

    #[test]
    fn classify_prefers_external_paths_over_finder_filename_string() {
        let item = ClipboardItem {
            entries: vec![
                ClipboardEntry::ExternalPaths(gpui::ExternalPaths(
                    vec![PathBuf::from("/tmp/shot.png")].into(),
                )),
                ClipboardEntry::String(gpui::ClipboardString::new("shot.png".into())),
            ],
        };
        match classify_clipboard_item(&item, false) {
            Some(ClipboardPaste::Paths(paths)) => assert_eq!(paths, vec![PathBuf::from("/tmp/shot.png")]),
            other => panic!("expected Paths, got {other:?}"),
        }
    }

    #[test]
    fn classify_detects_images_file_uris_and_plain_text() {
        let png_bytes = encode_png(2, 2, &[255; 16]).expect("encode 2x2 png");
        let img = gpui::Image::from_bytes(gpui::ImageFormat::Png, png_bytes);
        let img_item = ClipboardItem::new_image(&img);
        assert!(matches!(classify_clipboard_item(&img_item, false), Some(ClipboardPaste::Images(v)) if v.len() == 1));

        let dir = std::env::temp_dir();
        let uri = format!("file://{}", dir.to_string_lossy().replace(' ', "%20"));
        let uri_item = ClipboardItem::new_string(uri);
        match classify_clipboard_item(&uri_item, false) {
            Some(ClipboardPaste::Paths(paths)) => assert_eq!(paths, vec![dir.clone()]),
            other => panic!("expected Paths for existing file URI, got {other:?}"),
        }

        let plain_path_item = ClipboardItem::new_string(dir.to_string_lossy().into_owned());
        assert!(matches!(classify_clipboard_item(&plain_path_item, true), Some(ClipboardPaste::Paths(_))));
        assert!(matches!(classify_clipboard_item(&plain_path_item, false), Some(ClipboardPaste::Text(_))));

        let missing_uri = ClipboardItem::new_string("file:///definitely-nonexistent-turnout-path-xyz".into());
        assert!(matches!(classify_clipboard_item(&missing_uri, true), Some(ClipboardPaste::Text(_))));

        let plain = ClipboardItem::new_string("hello world".into());
        assert!(matches!(classify_clipboard_item(&plain, true), Some(ClipboardPaste::Text(t)) if t == "hello world"));
    }
}
