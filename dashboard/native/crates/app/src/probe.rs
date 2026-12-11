//! A development probe (cargo feature `probe`, never shipped): with `FLASHBOARD_PROBE=<folder>`
//! the running app reads commands from `<folder>/cmd`, feeds them to its windows as input and
//! writes what it saw, so a person or a script can drive and look at the real app without the
//! system's screen-recording or accessibility permissions.
//!
//! `<folder>/cmd` is one command per line, the first line `id <n>`. When every line has run the
//! probe writes `<folder>/done` (`id <n>` and one line per command) and removes `cmd`.
//!
//! - `windows`: each window's index, title and size.
//! - `win <index|title part>`: the window the next commands go to (default: the active one).
//! - `shot <name>`: the window's last frame as `<folder>/<name>.png`, in logical px (so its
//!   pixels are the coordinates `click` takes).
//! - `click <x> <y> [right] [double] [cmd|shift|alt|ctrl ...]`, `move <x> <y>`, `scroll <x> <y> <dy>`.
//! - `drag <x1> <y1> <x2> <y2>`.
//! - `key <stroke>` (`escape`, `cmd-k`), `type <text>`, `wait <ms>`, `resize <w> <h>`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui::{
    point, px, size, AnyWindowHandle, App, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, ScrollDelta,
    ScrollEvent, Window,
};

/// Starts the probe when `FLASHBOARD_PROBE` names a folder.
pub fn start(cx: &mut App) {
    let Some(folder) = std::env::var_os("FLASHBOARD_PROBE").map(PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&folder);
    eprintln!("flashboard: probe reading {}", folder.display());
    cx.spawn(async move |cx| {
        let mut target: Option<AnyWindowHandle> = None;
        loop {
            cx.background_executor().timer(Duration::from_millis(100)).await;
            let Ok(text) = std::fs::read_to_string(folder.join("cmd")) else { continue };
            let _ = std::fs::remove_file(folder.join("cmd"));
            let mut report = Vec::new();
            for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
                if let Some(id) = line.strip_prefix("id ") {
                    report.push(format!("id {id}"));
                    continue;
                }
                if let Some(ms) = line.strip_prefix("wait ").and_then(|ms| ms.parse().ok()) {
                    cx.background_executor().timer(Duration::from_millis(ms)).await;
                    report.push(format!("ok {line}"));
                    continue;
                }
                let result = cx.update(|cx| run(line, &mut target, &folder, cx));
                report.push(match result {
                    Ok(said) => format!("ok {line}{}", if said.is_empty() { String::new() } else { format!("\n{said}") }),
                    Err(why) => format!("err {line}: {why}"),
                });
                // Let the window draw what the input changed before the next line.
                cx.background_executor().timer(Duration::from_millis(250)).await;
            }
            let _ = std::fs::write(folder.join("done"), report.join("\n") + "\n");
        }
    })
    .detach();
}

/// Runs one command; the text it reports back.
fn run(line: &str, target: &mut Option<AnyWindowHandle>, folder: &Path, cx: &mut App) -> Result<String, String> {
    let (verb, rest) = line.split_once(' ').unwrap_or((line, ""));
    let args: Vec<&str> = rest.split_whitespace().collect();
    match verb {
        "windows" => {
            let mut lines = Vec::new();
            for (i, handle) in cx.windows().into_iter().enumerate() {
                let _ = handle.update(cx, |_, window, _| {
                    let s = window.viewport_size();
                    lines.push(format!("{i}: {:?} {}x{} active={}", window.window_title(), f32::from(s.width), f32::from(s.height), window.is_window_active()));
                });
            }
            return Ok(lines.join("\n"));
        }
        "win" => {
            let windows = cx.windows();
            let found = match rest.parse::<usize>() {
                Ok(i) => windows.get(i).copied(),
                Err(_) => windows.into_iter().find(|h| h.update(cx, |_, w, _| w.window_title().contains(rest)).unwrap_or(false)),
            };
            *target = Some(found.ok_or("no such window")?);
            return Ok(String::new());
        }
        _ => {}
    }
    let handle = match target.filter(|h| cx.windows().contains(h)) {
        Some(handle) => handle,
        None => cx.active_window().or_else(|| cx.windows().first().copied()).ok_or("no window")?,
    };
    let folder = folder.to_owned();
    let line = line.to_owned();
    handle
        .update(cx, move |_, window, cx| act(verb, &args, &line, &folder, window, cx))
        .map_err(|e| e.to_string())?
}

fn num(args: &[&str], i: usize) -> Result<f32, String> {
    args.get(i).and_then(|a| a.parse().ok()).ok_or_else(|| format!("argument {} is not a number", i + 1))
}

fn modifiers(args: &[&str]) -> Modifiers {
    Modifiers {
        platform: args.contains(&"cmd"),
        shift: args.contains(&"shift"),
        alt: args.contains(&"alt"),
        control: args.contains(&"ctrl"),
        ..Modifiers::default()
    }
}

fn act(verb: &str, args: &[&str], line: &str, folder: &Path, window: &mut Window, cx: &mut App) -> Result<String, String> {
    match verb {
        "shot" => {
            let name = args.first().ok_or("shot needs a name")?;
            window.refresh();
            let image = window.render_to_image().map_err(|e| e.to_string())?;
            let scale = window.scale_factor().round().max(1.0) as u32;
            save(&folder.join(format!("{name}.png")), image.width(), image.height(), image.as_raw(), scale)?;
            Ok(String::new())
        }
        "move" => {
            let at = point(px(num(args, 0)?), px(num(args, 1)?));
            window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position: at, pressed_button: None, modifiers: Modifiers::default() }), cx);
            Ok(String::new())
        }
        "click" => {
            let at = point(px(num(args, 0)?), px(num(args, 1)?));
            let button = if args.contains(&"right") { MouseButton::Right } else { MouseButton::Left };
            let mods = modifiers(args);
            let clicks = if args.contains(&"double") { 2 } else { 1 };
            window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position: at, pressed_button: None, modifiers: mods }), cx);
            for n in 1..=clicks {
                let down = window.dispatch_event(PlatformInput::MouseDown(MouseDownEvent { button, position: at, modifiers: mods, click_count: n, first_mouse: false }), cx);
                window.dispatch_event(PlatformInput::MouseUp(MouseUpEvent { button, position: at, modifiers: mods, click_count: n }), cx);
                let _ = down;
            }
            Ok(String::new())
        }
        "drag" => {
            let (from, to) = (point(px(num(args, 0)?), px(num(args, 1)?)), point(px(num(args, 2)?), px(num(args, 3)?)));
            let none = Modifiers::default();
            window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position: from, pressed_button: None, modifiers: none }), cx);
            window.dispatch_event(PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Left, position: from, modifiers: none, click_count: 1, first_mouse: false }), cx);
            for step in 1..=10 {
                let f = step as f32 / 10.0;
                let at = point(from.x + (to.x - from.x) * f, from.y + (to.y - from.y) * f);
                window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position: at, pressed_button: Some(MouseButton::Left), modifiers: none }), cx);
            }
            window.dispatch_event(PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position: to, modifiers: none, click_count: 1 }), cx);
            Ok(String::new())
        }
        "scroll" => {
            let at = point(px(num(args, 0)?), px(num(args, 1)?));
            let dy = num(args, 2)?;
            window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position: at, pressed_button: None, modifiers: Modifiers::default() }), cx);
            let result = window.dispatch_event(
                PlatformInput::Scroll(ScrollEvent { position: at, delta: ScrollDelta::Pixels(point(px(0.0), px(-dy))), modifiers: Modifiers::default(), touch_phase: Default::default(), source: Default::default() }),
                cx,
            );
            window.refresh();
            Ok(format!("propagate={} prevented={}", result.propagate, result.default_prevented))
        }
        "key" => {
            let text = args.first().ok_or("key needs a stroke")?.to_string();
            let stroke = Keystroke::parse_with_os(&text, gpui::OperatingSystem::Mac).ok().ok_or_else(|| format!("not a keystroke: {text}"))?;
            let handled = window.dispatch_keystroke(stroke, cx);
            Ok(if handled { String::new() } else { "(not handled)".to_owned() })
        }
        "type" => {
            let text = line.strip_prefix("type ").unwrap_or_default();
            for c in text.chars() {
                let key = if c == ' ' { "space".to_owned() } else { c.to_lowercase().to_string() };
                let mut stroke = Keystroke::parse_with_os(&key, gpui::OperatingSystem::Mac).ok().ok_or_else(|| format!("not a key: {key}"))?;
                stroke.modifiers.shift = c.is_uppercase();
                stroke.key_char = Some(c.to_string());
                window.dispatch_keystroke(stroke, cx);
            }
            Ok(String::new())
        }
        "resize" => {
            window.resize(size(px(num(args, 0)?), px(num(args, 1)?)));
            Ok(String::new())
        }
        other => Err(format!("unknown command {other:?}")),
    }
}

/// Writes RGBA pixels as a PNG, shrunk by `scale` (an average of each `scale`×`scale` block).
fn save(path: &Path, width: u32, height: u32, rgba: &[u8], scale: u32) -> Result<(), String> {
    let (w, h) = (width / scale, height / scale);
    let mut out = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0u32; 4];
            for dy in 0..scale {
                for dx in 0..scale {
                    let i = (((y * scale + dy) * width + x * scale + dx) * 4) as usize;
                    for c in 0..4 {
                        sum[c] += u32::from(rgba[i + c]);
                    }
                }
            }
            let o = ((y * w + x) * 4) as usize;
            for c in 0..4 {
                out[o + c] = (sum[c] / (scale * scale)) as u8;
            }
        }
    }
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().and_then(|mut writer| writer.write_image_data(&out)).map_err(|e| e.to_string())
}
