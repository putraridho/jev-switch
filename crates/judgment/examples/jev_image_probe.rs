//! Does showing Jev the screenshot change how Kael routes a turn?
//!
//! For each image given (at most five), asks Jev Kael's own routing question twice for each of
//! two prompts: once with the text alone, as Kael asks today, and once with the image attached
//! the way TypeSafe documents (`assets`, with the `TypeSafe-Danger-Zone-Images` header). Prints
//! each answer, the input tokens Jev billed and how long it took, then a summary to paste back.
//! The text-only question is the same for every image, so its answers across images show how
//! much Jev varies on its own, the noise an image's change has to stand out from.
//!
//! Run from the repository on a machine with a Jev key (`kael key`):
//!
//! ```text
//! cargo run -q -p kael-judgment --example jev_image_probe
//! cargo run -q -p kael-judgment --example jev_image_probe -- shot1.png shot2.jpg
//! ```
//!
//! With no images it uses the five sample screenshots in `examples/jev_image_probe_images`.
//! `--repeat 3` asks each pair three times, to tell a steady change from Jev's own drift.
//! The images and prompts are sent to TypeSafe with your key. Nothing names the files, and the
//! key is never printed. `--yes` skips the question before sending.

use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};

use kael_judgment::application::judge::Router;
use kael_judgment::application::wire::ChoiceAnswer;
use kael_judgment::domain::thresholds::CODE_STRONG_THRESHOLD;
use kael_judgment::infrastructure::typesafe_http::{endpoint, model, saved_key};
use kael_shared::infrastructure::env_file::lookup;

/// Most images one run sends, and most times each pair is asked (`--repeat`), so a run stays
/// under about 60 requests.
const IMAGES_MOST: usize = 5;
const REPEAT_MOST: usize = 3;
/// Jev 1.16's promotional input price through 2026-12-31, dollars per million tokens (output is free).
const PROMO_USD_PER_M: f64 = 0.021;
/// TypeSafe's image limits: each side 280 to 1568 pixels, 78,400 to 2,458,624 pixels in all, 16 MiB.
const SIDE: std::ops::RangeInclusive<u32> = 280..=1568;
const PIXELS: std::ops::RangeInclusive<u64> = 78_400..=2_458_624;
const BYTES_MOST: usize = 16 * 1024 * 1024;
/// The sample screenshots used when no image is given: a failing test in a terminal, a phone
/// page whose button overlaps its heading, an architecture sketch with a question written on
/// it, and two design pictures with no question on them (two workers racing on one row, and a
/// database schema), which show whether Jev reacts to the picture or only to text in it.
const SAMPLES: [&str; 5] = ["failing-test.png", "broken-layout.png", "architecture.png", "race.png", "schema.png"];
/// The two prompts asked of each image, both leaning on it: a bare order and a question.
const PROMPTS: [&str; 2] = ["fix this", "what is wrong here, and how should I fix it?"];

/// One image that passed TypeSafe's limits.
struct Image {
    format: &'static str,
    width: u32,
    height: u32,
    base64: String,
}

/// One answer from Jev.
struct Asked {
    answer: ChoiceAnswer,
    input_tokens: Option<u64>,
    took: Duration,
}

fn main() -> Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let yes = args.iter().any(|a| a == "--yes");
    args.retain(|a| a != "--yes");
    let repeat = match args.iter().position(|a| a == "--repeat") {
        Some(at) => {
            let n = args.get(at + 1).and_then(|n| n.parse::<usize>().ok()).filter(|n| (1..=REPEAT_MOST).contains(n));
            let Some(n) = n else { bail!("--repeat takes 1 to {REPEAT_MOST}") };
            args.drain(at..=at + 1);
            n
        }
        None => 1,
    };
    let strong_at = lookup("CODE_STRONG_THRESHOLD").and_then(|v| v.trim().parse::<f64>().ok()).unwrap_or(CODE_STRONG_THRESHOLD);
    if args.is_empty() {
        args = SAMPLES.iter().map(|name| format!("{}/examples/jev_image_probe_images/{name}", env!("CARGO_MANIFEST_DIR"))).collect();
        println!("No images given, so the sample screenshots are used: {}.", SAMPLES.join(", "));
    }
    if args.len() > IMAGES_MOST {
        bail!("at most {IMAGES_MOST} images, so the run stays under about 60 requests");
    }
    let key = saved_key().context("no Jev key found: run `kael key`, or set JEV_API_KEY")?;
    let url = endpoint(lookup("JEV_TYPESAFE_URL").as_deref());
    let model = model(lookup("JEV_MODEL").as_deref());

    let mut images = Vec::new();
    for (n, path) in args.iter().enumerate() {
        match read_image(path) {
            Ok(image) => {
                println!("img{}: {} {}x{}", n + 1, image.format, image.width, image.height);
                images.push((n + 1, image));
            }
            Err(why) => println!("img{}: left out, {why}", n + 1),
        }
    }
    if images.is_empty() {
        bail!("no image is within TypeSafe's limits");
    }
    let requests = images.len() * PROMPTS.len() * 2 * repeat;
    println!("\nThis sends {requests} requests to {model} at {url} with your Jev key, {} of them with an image.", requests / 2);
    if !yes && !confirm()? {
        println!("Nothing sent.");
        return Ok(());
    }

    let runtime = tokio::runtime::Runtime::new()?;
    let http = reqwest::Client::builder().timeout(Duration::from_secs(60)).build()?;
    let mut lines = Vec::new();
    let mut changed = 0;
    let mut moved = 0;
    let mut pairs = 0;
    let mut extra_tokens = Vec::new();
    let mut extra_ms = Vec::new();
    let mut billed: u64 = 0;
    let mut text_tiers: Vec<std::collections::BTreeSet<String>> = vec![Default::default(); PROMPTS.len()];
    let mut per_image: std::collections::BTreeMap<usize, (usize, usize)> = Default::default();
    for run in 1..=repeat {
        for (n, image) in &images {
            for (p, prompt) in PROMPTS.iter().enumerate() {
                let text = runtime.block_on(ask(&http, &url, &key, &model, prompt, None));
                let seen = runtime.block_on(ask(&http, &url, &key, &model, prompt, Some(image)));
                let tag = if repeat > 1 { format!("run{run} img{n} p{}", p + 1) } else { format!("img{n} p{}", p + 1) };
                let line = match (&text, &seen) {
                    (Ok(a), Ok(b)) => {
                        pairs += 1;
                        text_tiers[p].insert(a.answer.choice.clone());
                        if a.answer.choice != b.answer.choice {
                            changed += 1;
                        }
                        let entry = per_image.entry(*n).or_default();
                        entry.1 += 1;
                        if model_of(&a.answer, strong_at) != model_of(&b.answer, strong_at) {
                            moved += 1;
                            entry.0 += 1;
                        }
                        if let (Some(x), Some(y)) = (a.input_tokens, b.input_tokens) {
                            extra_tokens.push(y.saturating_sub(x));
                        }
                        billed += a.input_tokens.unwrap_or(0) + b.input_tokens.unwrap_or(0);
                        extra_ms.push(b.took.as_millis() as i64 - a.took.as_millis() as i64);
                        format!("{tag}: text {} -> {} | image {} -> {}", shown(a), model_of(&a.answer, strong_at), shown(b), model_of(&b.answer, strong_at))
                    }
                    _ => format!("{tag}: text {} | image {}", failure(&text), failure(&seen)),
                };
                println!("{line}");
                lines.push(line);
            }
        }
    }

    println!("\n--- paste from here ---");
    println!("model {model}, {} image(s), prompts: {}", images.len(), PROMPTS.iter().enumerate().map(|(i, p)| format!("p{}=\"{p}\"", i + 1)).collect::<Vec<_>>().join(" "));
    for (n, image) in &images {
        println!("img{n}: {} {}x{}", image.format, image.width, image.height);
    }
    for line in &lines {
        println!("{line}");
    }
    println!("tier changed with the image in {changed} of {pairs} pairs; the model Kael would pick changed in {moved}");
    for (n, (hits, of)) in &per_image {
        println!("img{n}: model changed in {hits} of {of}");
    }
    for (p, tiers) in text_tiers.iter().enumerate() {
        let tiers: Vec<_> = tiers.iter().map(String::as_str).collect();
        println!("p{} without an image, asked {} times, answered: {}", p + 1, images.len() * repeat, tiers.join(", "));
    }
    if !extra_tokens.is_empty() {
        let mean = extra_tokens.iter().sum::<u64>() / extra_tokens.len() as u64;
        println!("an image added {mean} input tokens on average");
    }
    if !extra_ms.is_empty() {
        let mean = extra_ms.iter().sum::<i64>() / extra_ms.len() as i64;
        println!("an image added {mean} ms on average");
    }
    println!("billed {billed} input tokens, about ${:.5} at the promotional price", billed as f64 * PROMO_USD_PER_M / 1e6);
    println!("--- to here ---");
    Ok(())
}

/// The model Kael would pick for `answer`, as the terminal and the gateway route: the cheap
/// model only when Jev is certain the request is simple, the strong one for reasoning at or
/// above `strong_at`, the mid model otherwise.
fn model_of(answer: &ChoiceAnswer, strong_at: f64) -> &'static str {
    match answer.choice.as_str() {
        "simple" if answer.confidence >= 1.0 => "cheap",
        "reasoning" if answer.confidence >= strong_at => "strong",
        _ => "mid",
    }
}

/// Ask before anything is sent.
fn confirm() -> Result<bool> {
    use std::io::Write;
    print!("Send them? [y/N] ");
    std::io::stdout().flush()?;
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer)?;
    Ok(matches!(answer.trim(), "y" | "Y" | "yes"))
}

/// Ask Kael's routing question about `prompt`, with `image` attached when given.
async fn ask(http: &reqwest::Client, url: &str, key: &str, model: &str, prompt: &str, image: Option<&Image>) -> Result<Asked> {
    let (mut state, questions) = Router::tier_request(prompt, "");
    let mut body = json!({ "model": model, "questions": questions });
    let mut request = http.post(url).header("authorization", format!("Bearer {key}"));
    if let Some(image) = image {
        let reference = "img-probe-1";
        state["attached_image"] = json!(reference);
        body["assets"] = json!({ reference: { "type": "image", "format": image.format, "data_base64": image.base64 } });
        request = request.header("TypeSafe-Danger-Zone-Images", "true");
    }
    body["state"] = state;
    let started = Instant::now();
    let response = request.json(&body).send().await.context("Jev could not be reached")?;
    let took = started.elapsed();
    let status = response.status();
    let text = response.text().await.context("reading Jev's answer")?;
    if !status.is_success() {
        bail!("{status}: {}", text.chars().take(200).collect::<String>());
    }
    let value: Value = serde_json::from_str(&text).context("Jev's answer is not JSON")?;
    let answer = Router::read_tier(&value["answers"])?;
    let input_tokens = value["usage"]["input_tokens"].as_u64();
    Ok(Asked { answer, input_tokens, took })
}

/// `simple 0.71 (412 tok, 310 ms)`.
fn shown(a: &Asked) -> String {
    let tokens = a.input_tokens.map_or("? tok".to_string(), |t| format!("{t} tok"));
    format!("{} {:.2} ({tokens}, {} ms)", a.answer.choice, a.answer.confidence, a.took.as_millis())
}

/// `ok` for an answer, or why it failed.
fn failure(r: &Result<Asked>) -> String {
    match r {
        Ok(a) => shown(a),
        Err(e) => format!("failed: {e:#}"),
    }
}

/// The image at `path`, if TypeSafe would take it: PNG or JPEG within its size limits.
fn read_image(path: &str) -> Result<Image, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("could not read it: {e}"))?;
    if bytes.len() > BYTES_MOST {
        return Err("larger than 16 MiB".into());
    }
    let (format, (width, height)) = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        ("png", png_size(&bytes).ok_or("an unreadable PNG")?)
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        ("jpg", jpeg_size(&bytes).ok_or("an unreadable JPEG")?)
    } else {
        return Err("not PNG or JPEG (convert GIF, WebP or HEIC first)".into());
    };
    if !SIDE.contains(&width) || !SIDE.contains(&height) || !PIXELS.contains(&(u64::from(width) * u64::from(height))) {
        return Err(format!("{width}x{height}: each side must be 280 to 1568 pixels"));
    }
    Ok(Image { format, width, height, base64: kael_shared::domain::base64::encode(&bytes) })
}

/// A PNG's width and height, from its IHDR chunk.
fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.get(12..16)? != b"IHDR" {
        return None;
    }
    let be = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    Some((be(16)?, be(20)?))
}

/// A JPEG's width and height, from its first start-of-frame marker.
fn jpeg_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let be16 = |at: usize| bytes.get(at..at + 2).map(|b| u32::from(u16::from_be_bytes([b[0], b[1]])));
    let mut at = 2;
    while at + 4 <= bytes.len() {
        if bytes[at] != 0xFF {
            return None;
        }
        let marker = bytes[at + 1];
        if marker == 0xFF {
            at += 1;
            continue;
        }
        if (0xD0..=0xD9).contains(&marker) || marker == 0x01 {
            at += 2;
            continue;
        }
        if matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
            return Some((be16(at + 7)?, be16(at + 5)?));
        }
        at += 2 + be16(at + 2)? as usize;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_and_jpeg_sizes_are_read_from_their_headers() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend_from_slice(&1280u32.to_be_bytes());
        png.extend_from_slice(&800u32.to_be_bytes());
        assert_eq!(png_size(&png), Some((1280, 800)));
        let jpeg = [0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x00, 0x00, 0xFF, 0xC0, 0x00, 0x11, 0x08, 0x03, 0x20, 0x05, 0x00];
        assert_eq!(jpeg_size(&jpeg), Some((1280, 800)));
        assert_eq!(jpeg_size(&[0xFF, 0xD8, 0x00]), None);
    }
}
