//! When a picture goes to Jev with the routing question, and which pictures Jev takes.
//!
//! On Jev 1.16 (two probes of 60 and 54 requests, 2026-12-19) a picture changed the route only
//! when the ask was written inside it: a vague prompt ("fix this") with a screenshot whose text
//! asked a hard question went to the strong model 6 of 6 times, while the same sketch with that
//! text covered, a deadlock graph and a CPU profile stayed on the mid model. Each picture costs
//! about 2,400 input tokens. So a picture is sent only with a short prompt that points at it,
//! where its words may be the whole ask, and only the first one Jev takes.

/// The picture formats Jev takes, named as its `assets` want them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    Png,
    Jpeg,
}

impl ImageFormat {
    /// The `format` value of a Jev image asset.
    pub fn wire_name(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpeg",
        }
    }
}

/// One picture ready to send with a routing question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutingImage {
    pub format: ImageFormat,
    /// The file's bytes as base64.
    pub data_base64: String,
}

/// Jev's limits on one picture (TypeSafe's image guide, 2026-12-18): each side 280 to 1568
/// pixels, 78,400 to 2,458,624 pixels in all, and at most 16 MiB.
pub const SIDE_FEWEST: u32 = 280;
pub const SIDE_MOST: u32 = 1568;
pub const PIXELS_FEWEST: u64 = 78_400;
pub const PIXELS_MOST: u64 = 2_458_624;
pub const BYTES_MOST: u64 = 16 * 1024 * 1024;
/// Largest file sent with a routing question, well under Jev's own limit: the judgment has
/// 3 seconds (`JEV_TIMEOUT_MS`), and a 16 MiB upload, 21 MiB as base64, would use them up on
/// an ordinary connection and leave the turn unrouted. A screenshot that fits Jev's sides is
/// usually well under 1 MiB.
pub const SENT_BYTES_MOST: u64 = 4 * 1024 * 1024;

/// Most words a prompt may have and still be sent with its picture.
const WORDS_MOST: usize = 12;
/// A prompt this short is vague whatever its words ("help", "fix", "what now").
const WORDS_ALWAYS: usize = 4;
/// Words that point at something shown rather than say what it is.
const POINTING: [&str; 14] =
    ["this", "that", "these", "those", "here", "it", "above", "shown", "screenshot", "screen", "picture", "image", "pic", "see"];

/// Whether `prompt` is short and vague enough that a picture attached to it may hold the ask:
/// at most [`WORDS_MOST`] words, not counting `[image: …]` marks, and either at most
/// [`WORDS_ALWAYS`] or with a word that points at the picture. A prompt that says what it
/// wants is routed on its words alone.
pub fn points_at_picture(prompt: &str) -> bool {
    let words: Vec<String> = without_image_marks(prompt)
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase())
        .filter(|w| !w.is_empty())
        .collect();
    if words.is_empty() || words.len() > WORDS_MOST {
        return false;
    }
    words.len() <= WORDS_ALWAYS || words.iter().any(|w| POINTING.contains(&w.as_str()) || w.strip_suffix("'s").or_else(|| w.strip_suffix("\u{2019}s")).is_some_and(|w| POINTING.contains(&w)))
}

/// `prompt` with each `[image: …]` mark left out: the mark names a file, not the ask.
fn without_image_marks(prompt: &str) -> String {
    let mut out = String::with_capacity(prompt.len());
    let mut rest = prompt;
    while let Some(at) = rest.find("[image: ") {
        out.push_str(&rest[..at]);
        match rest[at..].find(']') {
            Some(end) => rest = &rest[at + end + 1..],
            None => {
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// Why a picture was not sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LeftOut {
    /// Not a PNG or JPEG, or its size could not be read.
    NotPngOrJpeg,
    /// Outside Jev's limits on sides, pixels or bytes.
    OutsideLimits { width: u32, height: u32, bytes: u64 },
}

/// The format of `data` and whether Jev takes it, read from the file's own header.
pub fn check(data: &[u8]) -> Result<ImageFormat, LeftOut> {
    let (format, (width, height)) = if let Some(size) = png_size(data) {
        (ImageFormat::Png, size)
    } else if let Some(size) = jpeg_size(data) {
        (ImageFormat::Jpeg, size)
    } else {
        return Err(LeftOut::NotPngOrJpeg);
    };
    let bytes = data.len() as u64;
    let pixels = u64::from(width) * u64::from(height);
    let sides = (SIDE_FEWEST..=SIDE_MOST).contains(&width) && (SIDE_FEWEST..=SIDE_MOST).contains(&height);
    if sides && (PIXELS_FEWEST..=PIXELS_MOST).contains(&pixels) && bytes <= BYTES_MOST {
        Ok(format)
    } else {
        Err(LeftOut::OutsideLimits { width, height, bytes })
    }
}

/// Width and height from a PNG's IHDR chunk.
fn png_size(data: &[u8]) -> Option<(u32, u32)> {
    if !data.starts_with(b"\x89PNG\r\n\x1a\n") || data.get(12..16)? != b"IHDR" {
        return None;
    }
    let width = u32::from_be_bytes(data.get(16..20)?.try_into().ok()?);
    let height = u32::from_be_bytes(data.get(20..24)?.try_into().ok()?);
    Some((width, height))
}

/// Width and height from a JPEG's first start-of-frame segment.
fn jpeg_size(data: &[u8]) -> Option<(u32, u32)> {
    if !data.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    let mut at = 2;
    loop {
        while *data.get(at)? != 0xff {
            at += 1;
        }
        while *data.get(at)? == 0xff {
            at += 1;
        }
        let marker = *data.get(at)?;
        at += 1;
        if marker == 0xd8 || marker == 0x01 || (0xd0..=0xd7).contains(&marker) {
            continue;
        }
        if marker == 0xd9 || marker == 0xda {
            return None;
        }
        let len = usize::from(u16::from_be_bytes(data.get(at..at + 2)?.try_into().ok()?));
        let frame = matches!(marker, 0xc0..=0xcf) && !matches!(marker, 0xc4 | 0xc8 | 0xcc);
        if frame {
            let height = u16::from_be_bytes(data.get(at + 3..at + 5)?.try_into().ok()?);
            let width = u16::from_be_bytes(data.get(at + 5..at + 7)?.try_into().ok()?);
            return Some((u32::from(width), u32::from(height)));
        }
        if len < 2 {
            return None;
        }
        at += len;
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The first bytes of a PNG `width` by `height`; enough for [`check`].
    pub(crate) fn png_head(width: u32, height: u32) -> Vec<u8> {
        let mut data = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR".to_vec();
        data.extend_from_slice(&width.to_be_bytes());
        data.extend_from_slice(&height.to_be_bytes());
        data.extend_from_slice(&[8, 6, 0, 0, 0]);
        data
    }

    /// The first bytes of a JPEG `width` by `height`, with an APP0 segment before its frame.
    fn jpeg_head(width: u16, height: u16, marker: u8) -> Vec<u8> {
        let mut data = vec![0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10];
        data.extend_from_slice(b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0");
        data.extend_from_slice(&[0xff, marker, 0x00, 0x11, 0x08]);
        data.extend_from_slice(&height.to_be_bytes());
        data.extend_from_slice(&width.to_be_bytes());
        data.extend_from_slice(&[0x03, 0x01, 0x22, 0x00, 0x02, 0x11, 0x01, 0x03, 0x11, 0x01]);
        data
    }

    #[test]
    fn a_short_prompt_that_points_at_its_picture_sends_it() {
        for prompt in [
            "fix this",
            "fix this [image: /Users/r/Desktop/Screen Shot 2026-12-19.png]",
            "[image: /tmp/a.png] what is wrong here, and how should I fix it?",
            "what's this?",
            "help",
            "why",
            "see screenshot",
            "Why does it look like THAT?",
            "it\u{2019}s broken again",
        ] {
            assert!(points_at_picture(prompt), "{prompt}");
        }
    }

    #[test]
    fn a_prompt_that_says_what_it_wants_is_routed_on_its_words() {
        for prompt in [
            "",
            "   ",
            "[image: /tmp/a.png]",
            "rename the helper to parse_header and update callers",
            "add a retry with backoff to the upload client",
            "this is a long prompt that explains in detail what the screenshot shows and what to change",
        ] {
            assert!(!points_at_picture(prompt), "{prompt}");
        }
    }

    #[test]
    fn an_unclosed_image_mark_drops_the_rest_rather_than_counting_a_path() {
        assert!(points_at_picture("fix this [image: /a/b c d e f g h i j k l m n o p"));
    }

    #[test]
    fn png_and_jpeg_sizes_are_read_from_their_headers() {
        assert_eq!(png_size(&png_head(1200, 720)), Some((1200, 720)));
        assert_eq!(jpeg_size(&jpeg_head(1024, 768, 0xc0)), Some((1024, 768)));
        assert_eq!(jpeg_size(&jpeg_head(800, 600, 0xc2)), Some((800, 600)), "progressive JPEG");
        assert_eq!(jpeg_size(&jpeg_head(800, 600, 0xc4)), None, "a Huffman table is not a frame");
        assert_eq!(png_size(b"\x89PNG\r\n\x1a\n"), None, "cut short");
        assert_eq!(jpeg_size(&[0xff, 0xd8, 0xff]), None, "cut short");
        assert_eq!(jpeg_size(&[0xff, 0xd8, 0xff, 0xe0, 0x00, 0x00]), None, "a segment length under 2 cannot loop forever");
    }

    #[test]
    fn jev_takes_png_and_jpeg_within_its_limits_only() {
        assert_eq!(check(&png_head(1200, 720)), Ok(ImageFormat::Png));
        assert_eq!(check(&jpeg_head(1568, 1568, 0xc0)), Ok(ImageFormat::Jpeg));
        assert_eq!(check(&png_head(280, 280)), Ok(ImageFormat::Png), "the smallest it takes");
        assert!(matches!(check(&png_head(2880, 1800)), Err(LeftOut::OutsideLimits { width: 2880, height: 1800, .. })), "a Retina screenshot");
        assert!(matches!(check(&png_head(279, 900)), Err(LeftOut::OutsideLimits { .. })));
        assert_eq!(check(&png_head(1568, 1568)), Ok(ImageFormat::Png), "the largest it takes: 2,458,624 pixels");
        assert!(matches!(check(&png_head(1569, 400)), Err(LeftOut::OutsideLimits { .. })));
        assert_eq!(check(b"GIF89a....."), Err(LeftOut::NotPngOrJpeg));
        assert_eq!(check(b""), Err(LeftOut::NotPngOrJpeg));
        assert_eq!(ImageFormat::Jpeg.wire_name(), "jpeg");
    }
}
