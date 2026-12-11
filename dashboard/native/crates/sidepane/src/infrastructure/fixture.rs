//! The design's pane (V1 to V3, F1 to F3): Claude checking the Appearance screen it just made, a
//! folder holding that screen, and the page as a still picture. Nothing here starts a browser
//! or touches the disk.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::application::ports::{Browser, Encoding, Files, FolderError, Frame, Listing, Loaded, Page, PageError, Wake};
use crate::domain::preview::{Actor, Console, Preview, Server, Verb, Width};
use crate::domain::tree::{Changed, Entry};

/// The page in the design: the Appearance screen, light and dark, as PNGs. The app hands in
/// the pictures Chat's media samples already carry, so they are in the binary once.
#[derive(Clone, Copy, Debug)]
pub struct Pictures {
    /// The page in the light theme.
    pub light: &'static [u8],
    /// The page in the dark theme.
    pub dark: &'static [u8],
}

/// The pictures' size.
const SHOT: (u32, u32) = (1440, 900);

/// The address the design's page shows.
pub const URL: &str = "http://localhost:5173/settings/appearance";
/// The design's dev command.
pub const COMMAND: &str = "pnpm dev";

/// The design's page: a still picture of the Appearance screen. Clicking the left half of the
/// theme control shows it light, the right half dark, so the picture answers like a page.
pub struct SamplePage {
    pictures: Pictures,
    url: Mutex<String>,
    dark: Mutex<bool>,
    sequence: AtomicU64,
    wake: Wake,
}

impl SamplePage {
    fn frame_of(&self, dark: bool) -> Arc<Frame> {
        let bytes = if dark { self.pictures.dark } else { self.pictures.light };
        Arc::new(Frame { width: SHOT.0, height: SHOT.1, encoding: Encoding::Png, bytes: Arc::new(bytes.to_vec()), sequence: self.sequence.load(Ordering::Acquire) })
    }
}

impl Page for SamplePage {
    fn go(&self, url: &str) {
        if let Ok(mut at) = self.url.lock() {
            url.clone_into(&mut at);
        }
        (self.wake)();
    }

    fn reload(&self) {
        (self.wake)();
    }

    fn back(&self) {}

    fn forward(&self) {}

    fn click(&self, x: f32, y: f32) {
        // The theme control: the middle of the content column, a third of the way down.
        if (0.26..0.7).contains(&x) && (0.2..0.4).contains(&y) {
            if let Ok(mut dark) = self.dark.lock() {
                *dark = x > 0.45;
            }
            self.sequence.fetch_add(1, Ordering::AcqRel);
            (self.wake)();
        }
    }

    fn key(&self, _: &str, _: Option<&str>) {}

    fn scroll(&self, _: f32, _: f32, _: f32) {}

    fn resize(&self, _: Width, _: (u32, u32)) {}

    fn url(&self) -> String {
        self.url.lock().map(|u| u.clone()).unwrap_or_default()
    }

    fn frame(&self) -> Option<Arc<Frame>> {
        Some(self.frame_of(self.dark.lock().map(|d| *d).unwrap_or(true)))
    }

    fn server(&self) -> Server {
        Server::Up
    }

    fn console(&self) -> Console {
        Console { errors: 0, requests: 14 }
    }

    fn set_watching(&self, _: bool) {}

    fn close(&self) {}
}

/// Opens the design's page, drawn with `0`.
#[derive(Clone, Copy, Debug)]
pub struct SampleBrowser(pub Pictures);

impl Browser for SampleBrowser {
    fn open(&self, url: &str, wake: Wake) -> Result<Arc<dyn Page>, PageError> {
        Ok(Arc::new(SamplePage { pictures: self.0, url: Mutex::new(url.to_owned()), dark: Mutex::new(true), sequence: AtomicU64::new(1), wake }))
    }
}

/// The log's screenshots in V1 and V2: the light page, then the dark one.
pub fn shots(pictures: Pictures) -> Vec<Arc<Frame>> {
    [pictures.light, pictures.dark].iter().enumerate().map(|(i, bytes)| Arc::new(Frame { width: SHOT.0, height: SHOT.1, encoding: Encoding::Png, bytes: Arc::new(bytes.to_vec()), sequence: i as u64 })).collect()
}

/// What Claude writes over Appearance.svelte in F2 while you have line 19 unsaved: the save
/// moves into the store's call.
pub fn claudes_rewrite() -> String {
    APPEARANCE.replace("    onchange={() => settings.save()}\n", "    onchange={() => settings.save(\"theme\")}\n")
}

/// V1: Claude is checking the page, at step 4 of 6 (it just clicked Dark).
pub fn checking() -> Preview {
    let mut page = Preview::at(URL);
    page.server = Server::Up;
    page.command = Some(COMMAND.to_owned());
    page.console.requests = 14;
    let _ = page.record(Actor::Claude, Verb::Open, "localhost:5173/settings", Some("0.4 s"));
    let _ = page.record(Actor::Claude, Verb::Click, "“Appearance” in the side list", None);
    let _ = page.record(Actor::Claude, Verb::Shot, "appearance-light.png", None);
    page.attach_shot(0, Some("1280 × 800"));
    let _ = page.record(Actor::Claude, Verb::Click, "“Dark” in Theme", None);
    page.click = Some((0.55, 0.27, 4));
    page.plan(Verb::Shot, "appearance-dark.png");
    page.plan(Verb::Read, "console");
    page
}

/// V2: you took over after Claude's dark screenshot and moved the text size.
pub fn taken_over() -> Preview {
    let mut page = checking();
    let _ = page.record(Actor::Claude, Verb::Shot, "appearance-dark.png", None);
    page.attach_shot(1, Some("1280 × 800"));
    page.take_over();
    let _ = page.record(Actor::You, Verb::Click, "“Text size” slider", None);
    page
}

/// The design's Appearance.svelte, as Claude left it.
pub const APPEARANCE: &str = r#"<script lang="ts">
  import { settings } from "../../stores/settings.svelte";
  import Segmented from "../../ui/Segmented.svelte";

  const themes = ["System", "Light", "Dark"] as const;
</script>

<section class="appearance">
  <h1>Appearance</h1>
  <label for="theme">Theme</label>
  <Segmented
    id="theme"
    items={themes}
    bind:value={settings.theme}
    onchange={() => settings.save()}
  />

  <label for="accent">Accent</label>
  <Swatches id="accent" bind:value={settings.accent} />

  <label for="size">Text size</label>
  <Slider id="size" min={12} max={18} bind:value={settings.textSize} />
</section>
"#;

/// The line you typed in F1 and haven't saved (line 19).
pub const YOUR_LINE: (usize, &str) = (18, r#"  <Swatches id="accent" bind:value={settings.accent} size="sm" />"#);

/// Where the design's Appearance.svelte is.
pub const APPEARANCE_PATH: &str = "src/screens/settings/Appearance.svelte";
/// The design's settings store.
pub const STORE_PATH: &str = "src/stores/settings.svelte.ts";

const STORE: &str = "export const settings = $state({\n  theme: \"System\",\n  accent: \"ink\",\n  textSize: 14,\n  save() {\n    localStorage.setItem(\"settings\", JSON.stringify(this));\n  },\n});\n";

/// The files of the design's folder; the ones not shown in full are a line each.
const FILES: [&str; 11] = [
    APPEARANCE_PATH,
    "src/screens/settings/Keyboard.svelte",
    "src/screens/settings/Providers.svelte",
    "src/screens/Chat.svelte",
    STORE_PATH,
    "src/stores/usage.svelte.ts",
    "src/styles/tokens.css",
    "tests/appearance.spec.ts",
    "docs/screens/appearance.md",
    "package.json",
    "README.md",
];

/// The design's folder, in memory: writes are kept for the run.
pub struct SampleFolder {
    files: Mutex<BTreeMap<String, String>>,
    stamp: AtomicU64,
}

impl Default for SampleFolder {
    fn default() -> Self {
        let files = FILES
            .iter()
            .map(|path| {
                let text = match *path {
                    APPEARANCE_PATH => APPEARANCE.to_owned(),
                    STORE_PATH => STORE.to_owned(),
                    other => format!("// {other}\n"),
                };
                ((*path).to_owned(), text)
            })
            .collect();
        Self { files: Mutex::new(files), stamp: AtomicU64::new(1) }
    }
}

impl SampleFolder {
    /// Claude writes `text` to `path` (the conflict frame), as a turn would.
    pub fn claude_writes(&self, path: &str, text: &str) {
        if let Ok(mut files) = self.files.lock() {
            files.insert(path.to_owned(), text.to_owned());
        }
        self.stamp.fetch_add(1, Ordering::AcqRel);
    }
}

impl Listing for SampleFolder {
    fn name(&self) -> String {
        "jev-switch".to_owned()
    }

    fn is_worktree(&self) -> bool {
        true
    }

    fn entries(&self) -> Result<Vec<Entry>, FolderError> {
        let files = self.files.lock().map(|f| f.keys().cloned().collect::<Vec<_>>()).unwrap_or_default();
        let mut dirs = BTreeSet::new();
        for file in &files {
            let mut at = crate::domain::tree::parent_of(file);
            while !at.is_empty() && dirs.insert(at.to_owned()) {
                at = crate::domain::tree::parent_of(at);
            }
        }
        Ok(dirs.iter().map(|d| Entry::dir(d)).chain(files.iter().map(|f| Entry::file(f))).collect())
    }

    fn changed(&self) -> Vec<Changed> {
        vec![Changed { path: APPEARANCE_PATH.to_owned(), added: 24, removed: 9 }, Changed { path: STORE_PATH.to_owned(), added: 6, removed: 0 }]
    }

    fn changed_lines(&self, path: &str) -> BTreeSet<usize> {
        match path {
            APPEARANCE_PATH => BTreeSet::from([2, 4, 10, 11, 12, 13, 14, 15]),
            _ => BTreeSet::new(),
        }
    }

    fn stamp(&self) -> u64 {
        self.stamp.load(Ordering::Acquire)
    }
}

impl Files for SampleFolder {
    fn read(&self, path: &str) -> Result<Loaded, FolderError> {
        let text = self.files.lock().ok().and_then(|f| f.get(path).cloned()).ok_or(FolderError::Gone)?;
        Ok(Loaded { bytes: text.len() as u64, lines: text.lines().count(), text: Some(text), executable: false })
    }

    fn write(&self, path: &str, text: &str) -> Result<(), FolderError> {
        self.claude_writes(path, text);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two different pictures; their bytes don't matter here.
    const TEST: Pictures = Pictures { light: b"light", dark: b"dark" };

    #[test]
    fn the_design_check_is_at_step_four_of_six() {
        let page = checking();
        assert_eq!(page.current().map(|a| a.step), Some(4));
        assert_eq!(page.steps(), 6);
        let taken = taken_over();
        assert_eq!(taken.driver(), Actor::You);
        assert_eq!(taken.current().map(|a| a.by), Some(Actor::You));
        assert_eq!(taken.shots(), 2);
    }

    #[test]
    fn the_design_folder_holds_the_appearance_screen() {
        let folder = SampleFolder::default();
        let loaded = folder.read(APPEARANCE_PATH).unwrap();
        assert_eq!(loaded.lines, 23);
        assert!(loaded.text.unwrap().lines().nth(YOUR_LINE.0).unwrap().contains("Swatches"));
        assert!(folder.entries().unwrap().contains(&Entry::dir("src/screens/settings")));
        assert_ne!(claudes_rewrite(), APPEARANCE);
        assert_eq!(shots(TEST).len(), 2);
        let before = folder.stamp();
        folder.write(STORE_PATH, "x").unwrap();
        assert_ne!(folder.stamp(), before);
    }

    #[test]
    fn the_sample_page_answers_a_click_on_the_theme_control() {
        let page = SampleBrowser(TEST).open(URL, Arc::new(|| {})).unwrap();
        let dark = page.frame().unwrap();
        page.click(0.3, 0.3);
        let light = page.frame().unwrap();
        assert_ne!(dark.sequence, light.sequence);
        assert_ne!(dark.bytes, light.bytes);
    }
}
