//! The attached picture that goes to Jev with a turn's routing question, read from disk.
//! When a picture goes, and which pictures Jev takes, is `kael_judgment::domain::routing_image`'s
//! call; this file only reads the candidates.

use std::path::{Path, PathBuf};

use kael_judgment::domain::routing_image::{check, points_at_picture, RoutingImage, SENT_BYTES_MOST};
use kael_shared::domain::base64;

/// The first of `images` that Jev takes, when `prompt` is short and points at it; else none.
/// At most one picture goes, since each costs about 2,400 input tokens. A file that cannot
/// be read, is not a PNG or JPEG, or is outside Jev's limits is passed over: the model still
/// gets every picture, only the routing question goes without it. So is a file over
/// [`SENT_BYTES_MOST`], whose upload would outlast the routing wait. Relative paths are read
/// from `dir`.
pub fn for_routing(prompt: &str, images: &[PathBuf], dir: &Path) -> Vec<RoutingImage> {
    if images.is_empty() || !points_at_picture(prompt) {
        return Vec::new();
    }
    images.iter().find_map(|path| read(&if path.is_absolute() { path.clone() } else { dir.join(path) })).into_iter().collect()
}

/// `path` as a picture Jev takes, or `None`.
fn read(path: &Path) -> Option<RoutingImage> {
    if std::fs::metadata(path).ok()?.len() > SENT_BYTES_MOST {
        return None;
    }
    let data = std::fs::read(path).ok()?;
    let format = check(&data).ok()?;
    Some(RoutingImage { format, data_base64: base64::encode(&data) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use kael_judgment::domain::routing_image::ImageFormat;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut data = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR".to_vec();
        data.extend_from_slice(&width.to_be_bytes());
        data.extend_from_slice(&height.to_be_bytes());
        data.extend_from_slice(&[8, 6, 0, 0, 0]);
        data
    }

    #[test]
    fn the_first_picture_jev_takes_goes_with_a_vague_prompt() {
        let dir = kael_testkit::temp_folder::Dir::new();
        std::fs::write(dir.path().join("huge.png"), png(2880, 1800)).unwrap();
        std::fs::write(dir.path().join("notes.gif"), b"GIF89a").unwrap();
        std::fs::write(dir.path().join("shot.png"), png(1200, 720)).unwrap();
        std::fs::write(dir.path().join("second.png"), png(800, 600)).unwrap();
        let images: Vec<PathBuf> = ["missing.png", "huge.png", "notes.gif", "shot.png", "second.png"].into_iter().map(PathBuf::from).collect();
        let sent = for_routing("fix this [image: shot.png]", &images, dir.path());
        assert_eq!(sent, vec![RoutingImage { format: ImageFormat::Png, data_base64: base64::encode(&png(1200, 720)) }], "only the first that fits, read from the project folder");
        let absolute = vec![dir.path().join("second.png")];
        assert_eq!(for_routing("what's wrong here?", &absolute, Path::new("/nowhere")).len(), 1, "an absolute path is read as is");
    }

    #[test]
    fn nothing_goes_with_a_prompt_that_says_what_it_wants_or_without_a_picture_that_fits() {
        let dir = kael_testkit::temp_folder::Dir::new();
        std::fs::write(dir.path().join("shot.png"), png(1200, 720)).unwrap();
        std::fs::write(dir.path().join("huge.png"), png(2880, 1800)).unwrap();
        let shot = vec![PathBuf::from("shot.png")];
        assert!(for_routing("add a retry with backoff to the upload client and log each attempt", &shot, dir.path()).is_empty());
        assert!(for_routing("fix this", &[], dir.path()).is_empty());
        assert!(for_routing("fix this", &[PathBuf::from("huge.png")], dir.path()).is_empty());
        let mut heavy = png(1200, 720);
        heavy.resize(SENT_BYTES_MOST as usize + 1, 0);
        std::fs::write(dir.path().join("heavy.png"), heavy).unwrap();
        assert!(for_routing("fix this", &[PathBuf::from("heavy.png")], dir.path()).is_empty(), "too slow to upload in the routing wait");
    }
}
