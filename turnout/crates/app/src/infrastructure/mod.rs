//! Live `jev-chat-io` / `jev-usage-io` wiring, `--check-text` font raster check and RGBA PNG writer.

use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use gpui::{font, point, px, PlatformTextSystem, RenderGlyphParams};
use jev_chat_core::ipc::ChatMode;
use turnout_conversation::application::ConversationSource;
use turnout_conversation::infrastructure::center_from_live_chat;
use turnout_conversation::CenterColumnModel;
use turnout_details::application::DetailsSource;
use turnout_details::infrastructure::default_details;
use turnout_details::DetailsSidebar;
use turnout_kit::infrastructure::fonts;
use turnout_kit::{MONO, SANS, SERIF};
use turnout_sessions::application::SessionsSource;
use turnout_sessions::infrastructure::sidebar_from_live_history;
use turnout_sessions::SessionsSidebar;

use crate::application::LiveServices;

const FACES: [&str; 3] = [SANS, MONO, SERIF];

/// Verifies that `text` loads Turnout's bundled `DM Sans`, `DM Mono` and `Instrument Serif` faces
/// and rasterizes a non-empty `'A'` glyph in each.
pub fn check_bundled_faces(text: &dyn PlatformTextSystem) -> Result<(), String> {
    text.add_fonts(fonts::all())
        .map_err(|why| format!("bundled fonts failed to load: {why}"))?;
    for family in FACES {
        let id = text
            .font_id(&font(family))
            .map_err(|why| format!("{family} not found: {why}"))?;
        let glyph = text
            .glyph_for_char(id, 'A')
            .ok_or_else(|| format!("{family} has no glyph for 'A'"))?;
        let params = RenderGlyphParams {
            font_id: id,
            glyph_id: glyph,
            font_size: px(16.0),
            subpixel_variant: point(0, 0),
            scale_factor: 2.0,
            is_emoji: false,
            subpixel_rendering: false,
            dilation: 0,
        };
        let bounds = text
            .glyph_raster_bounds(&params)
            .map_err(|why| format!("{family} raster failed: {why}"))?;
        if bounds.size.width.0 <= 0 || bounds.size.height.0 <= 0 {
            return Err(format!("{family} drew zero pixels"));
        }
    }
    Ok(())
}

/// Runs [`check_bundled_faces`] on the host platform's headless text system and exits `0` or `1`.
pub fn run_text_check_and_exit() -> ! {
    let platform = gpui_platform::current_platform(!cfg!(target_os = "windows"));
    match check_bundled_faces(platform.text_system().as_ref()) {
        Ok(()) => {
            println!("turnout: text draws ({})", FACES.join(", "));
            std::process::exit(0);
        }
        Err(why) => {
            eprintln!("turnout: {why}");
            std::process::exit(1);
        }
    }
}

/// Downscales `rgba` (`width × height`) by integer `scale` (`>= 1`) and writes a logical-pixel RGBA PNG to `path`.
pub fn save_scaled_png(path: &Path, width: u32, height: u32, rgba: &[u8], scale: u32) -> Result<(), String> {
    let s = scale.max(1);
    let (w, h) = (width / s, height / s);
    if w == 0 || h == 0 {
        return Err("empty capture dimensions".to_owned());
    }
    let mut out = vec![0_u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0_u32; 4];
            for dy in 0..s {
                for dx in 0..s {
                    let idx = (((y * s + dy) * width + (x * s + dx)) * 4) as usize;
                    for c in 0..4 {
                        sum[c] += u32::from(rgba[idx + c]);
                    }
                }
            }
            let dst = ((y * w + x) * 4) as usize;
            let denom = s * s;
            for c in 0..4 {
                out[dst + c] = ((sum[c] + denom / 2) / denom) as u8;
            }
        }
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    let file = File::create(path).map_err(|e| e.to_string())?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&out))
        .map_err(|e| e.to_string())
}

struct LiveSessionReader {
    folder_display: String,
}

impl SessionsSource for LiveSessionReader {
    fn load_sidebar(&self) -> SessionsSidebar {
        let page = jev_chat_io::engine_bridge::history_page(None, None, None, 12);
        sidebar_from_live_history(&self.folder_display, &[], &page.entries)
    }
}

struct LiveConversationReader {
    folder_name: String,
}

impl ConversationSource for LiveConversationReader {
    fn load_center(&self) -> CenterColumnModel {
        let page = jev_chat_io::engine_bridge::history_page(None, None, None, 1);
        let title = page
            .entries
            .first()
            .map(|e| e.title.as_str())
            .filter(|t| !t.is_empty())
            .unwrap_or(&self.folder_name);
        center_from_live_chat(title, &[], ChatMode::Ask, false, "", None, &[])
    }
}

struct LiveDetailsReader;

impl DetailsSource for LiveDetailsReader {
    fn load_details(&self) -> DetailsSidebar {
        default_details()
    }
}

fn shorten_home(path: &Path, home: Option<&Path>) -> String {
    if let Some(h) = home {
        if let Ok(rel) = path.strip_prefix(h) {
            let tail = rel.to_string_lossy();
            return if tail.is_empty() { "~".to_owned() } else { format!("~/{tail}") };
        }
    }
    path.to_string_lossy().into_owned()
}

/// Builds live services rooted at the current git repository or working directory.
pub fn build_live_services() -> LiveServices {
    let cwd = std::env::current_dir().ok();
    let home = std::env::var_os("HOME").filter(|h| !h.is_empty()).map(PathBuf::from);
    let workspace = jev_chat_io::service::default_workspace(cwd, home.clone());
    let folder_display = shorten_home(&workspace, home.as_deref());
    let folder_name = workspace
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Turnout".to_owned());
    let _ = jev_usage_io::wiring::app_dir();
    LiveServices {
        sessions: Box::new(LiveSessionReader { folder_display }),
        conversation: Box::new(LiveConversationReader { folder_name }),
        details: Box::new(LiveDetailsReader),
    }
}
