//! `compare <design-dir> <capture-dir> <out-dir>`: compares captured frames with the design's PNGs. Writes a
//! side-by-side image per frame and a diff image (changed pixels in red over a faded design), and prints the
//! share of pixels that differ.

use crate::pil::Rgb;
use crate::pytext;
use std::fs::File;
use std::io::{BufReader, BufWriter};
use std::path::Path;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Per-channel luma difference above which a pixel counts as changed (text antialiasing is noisier).
const THRESHOLD: u8 = 48;
const FADE: f32 = 0.7;
const RED: [u8; 3] = [220, 30, 30];

/// A PNG as `Image.open(path).convert("RGB")` reads it: alpha dropped, grey widened, 16 bits cut to 8.
fn load(path: &Path) -> Result<Rgb> {
    let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| format!("{}: {e}", path.display()))?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or("image too large")?];
    let info = reader.next_frame(&mut buf).map_err(|e| format!("{}: {e}", path.display()))?;
    let (width, height) = (info.width as usize, info.height as usize);
    let channels = info.color_type.samples();
    let data = buf[..info.buffer_size()]
        .chunks_exact(channels)
        .flat_map(|px| match channels {
            1 | 2 => [px[0], px[0], px[0]],
            _ => [px[0], px[1], px[2]],
        })
        .collect();
    Ok(Rgb { width, height, data })
}

fn save(path: &Path, img: &Rgb) -> Result<()> {
    let file = File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), img.width as u32, img.height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&img.data)?;
    Ok(())
}

/// The diff picture: `changed` pixels red, the others the design faded toward white.
fn diff_image(design: &Rgb, changed: &[bool]) -> Rgb {
    let mut faded = design.blend_white(FADE);
    for (px, _) in faded.data.as_chunks_mut::<3>().0.iter_mut().zip(changed).filter(|(_, c)| **c) {
        *px = RED;
    }
    faded
}

/// The design on the left, the capture on the right.
fn side_by_side(design: &Rgb, capture: &Rgb) -> Rgb {
    let row = design.width * 3;
    let mut data = Vec::with_capacity(row * 2 * design.height);
    for (a, b) in design.data.chunks_exact(row).zip(capture.data.chunks_exact(row)) {
        data.extend_from_slice(a);
        data.extend_from_slice(b);
    }
    Rgb { width: design.width * 2, height: design.height, data }
}

/// Writes the two images for one frame and returns the share of pixels that differ.
fn compare(design: &Path, capture: &Path, out: &Path) -> Result<f64> {
    let a = load(design)?;
    let mut b = load(capture)?;
    if (b.width, b.height) != (a.width, a.height) {
        b = b.resize(a.width, a.height);
    }
    let changed: Vec<bool> = a.luma_difference(&b).iter().map(|&v| v > THRESHOLD).collect();
    let share = changed.iter().filter(|c| **c).count() as f64 / (a.width * a.height) as f64;
    let stem = pytext::stem(design);
    save(&out.join(format!("{stem}-diff.png")), &diff_image(&a, &changed))?;
    save(&out.join(format!("{stem}-side.png")), &side_by_side(&a, &b))?;
    Ok(share)
}

/// Compares every `*.png` of `design_dir` that `capture_dir` also has, printing one line per frame.
pub fn run(design_dir: &Path, capture_dir: &Path, out: &Path) -> Result<()> {
    std::fs::create_dir_all(out)?;
    for design in pytext::glob_ext(design_dir, "png")? {
        let capture = capture_dir.join(design.file_name().unwrap_or_default());
        if capture.exists() {
            let share = compare(&design, &capture, out)?;
            println!("{}: {:.2}% of pixels differ", pytext::stem(&design), share * 100.0);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px(w: usize, h: usize, rgb: [u8; 3]) -> Rgb {
        Rgb { width: w, height: h, data: rgb.iter().copied().cycle().take(w * h * 3).collect() }
    }

    #[test]
    fn side_by_side_puts_the_design_left_of_the_capture() {
        let s = side_by_side(&px(2, 2, [1, 2, 3]), &px(2, 2, [4, 5, 6]));
        assert_eq!((s.width, s.height), (4, 2));
        assert_eq!(&s.data[..12], [1, 2, 3, 1, 2, 3, 4, 5, 6, 4, 5, 6]);
    }

    #[test]
    fn diff_image_paints_changed_pixels_red_over_a_faded_design() {
        let d = diff_image(&px(2, 1, [0, 0, 0]), &[true, false]);
        assert_eq!(d.data, [220, 30, 30, 178, 178, 178]);
    }

    #[test]
    fn compare_reports_the_changed_share_and_writes_both_images() {
        let dir = std::env::temp_dir().join(format!("fb-compare-{}", std::process::id()));
        let (design, capture, out) = (dir.join("d"), dir.join("c"), dir.join("o"));
        std::fs::create_dir_all(&design).unwrap();
        std::fs::create_dir_all(&capture).unwrap();
        save(&design.join("a.png"), &px(2, 2, [0, 0, 0])).unwrap();
        let mut moved = px(2, 2, [0, 0, 0]);
        moved.data[..3].copy_from_slice(&[255, 255, 255]);
        save(&capture.join("a.png"), &moved).unwrap();
        let share = compare(&design.join("a.png"), &capture.join("a.png"), &{
            std::fs::create_dir_all(&out).unwrap();
            out.clone()
        })
        .unwrap();
        let side = load(&out.join("a-side.png")).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(share, 0.25);
        assert_eq!((side.width, side.height), (4, 2));
    }
}
