//! Media and the preview: what kind a file is, what the preview overlay shows for it, and the
//! [`Preview`] aggregate that holds one open overlay (the set, the place in it, zoom, time).
//!
//! Pure: reading files, decoding pictures and opening the system's apps happen behind the
//! ports in [`crate::application::media`]. The design is "Media & attachments": one overlay for
//! every kind, one enum matched in one place, so a new kind is one variant and one body.

use std::path::Path;
use std::sync::Arc;

use super::attachment::Bytes;

/// What a file is, for the preview. Decided by one pure function of its name and mode bits.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Kind {
    /// png jpg gif webp svg avif heic: fit to the body, zoom and pan.
    Image,
    /// mp4 mov webm m4v: the frame with a control row.
    Video,
    /// mp3 m4a wav ogg flac: the waveform as dots.
    Audio,
    /// pdf: pages on the desk.
    Pdf,
    /// Text and code: mono with line numbers.
    Code,
    /// md markdown: rendered in the reading column.
    Markdown,
    /// Anything else: the fallback, with the facts.
    Other,
    /// A program (exe, app, a file with the executable bit): never opened, only revealed.
    Program,
}

/// Extensions of programs, which are never opened.
const PROGRAMS: [&str; 10] = ["exe", "msi", "app", "dmg", "pkg", "bat", "cmd", "ps1", "command", "appimage"];

/// Text and code, by extension (any other UTF-8 text is found by reading it).
const CODE: [&str; 40] = [
    "txt", "css", "scss", "js", "mjs", "ts", "tsx", "jsx", "json", "toml", "yaml", "yml", "rs", "py", "rb", "go", "java", "c", "h", "cpp", "hpp", "cs", "swift", "kt", "sh", "zsh", "bash", "svelte", "html", "xml", "sql", "lua",
    "php", "log", "csv", "ini", "conf", "env", "lock", "diff",
];

/// The extension of `name`, lower-cased; none for "Makefile" or ".env".
pub fn extension(name: &str) -> Option<String> {
    let (stem, ext) = name.rsplit_once('.')?;
    (!stem.is_empty() && !ext.is_empty()).then(|| ext.to_ascii_lowercase())
}

/// Whether a file named `name` with mode bits `mode` (unix permissions, when known) is a
/// program: one of the program extensions, or any file with an executable bit.
pub fn is_program(name: &str, mode: Option<u32>) -> bool {
    extension(name).is_some_and(|e| PROGRAMS.contains(&e.as_str())) || mode.is_some_and(|m| m & 0o111 != 0)
}

/// The kind of a file named `name` with mode bits `mode`.
pub fn kind_of(name: &str, mode: Option<u32>) -> Kind {
    if is_program(name, mode) {
        return Kind::Program;
    }
    match extension(name).as_deref() {
        Some("png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "avif" | "heic") => Kind::Image,
        Some("mp4" | "mov" | "webm" | "m4v") => Kind::Video,
        Some("mp3" | "m4a" | "wav" | "ogg" | "flac") => Kind::Audio,
        Some("pdf") => Kind::Pdf,
        Some("md" | "markdown") => Kind::Markdown,
        Some(e) if CODE.contains(&e) => Kind::Code,
        None if matches!(name, "Makefile" | "Dockerfile" | "LICENSE" | "README") => Kind::Code,
        _ => Kind::Other,
    }
}

impl Kind {
    /// The kind's name in the bar, when no better label is known ("Image", "PDF document").
    pub const fn label(self) -> &'static str {
        match self {
            Self::Image => "Image",
            Self::Video => "Video",
            Self::Audio => "Audio",
            Self::Pdf => "PDF document",
            Self::Code => "Text",
            Self::Markdown => "Markdown",
            Self::Other => "File",
            Self::Program => "Program",
        }
    }

    /// Whether Copy puts something on the clipboard (the image or the text, never a file).
    pub const fn copies(self) -> bool {
        matches!(self, Self::Image | Self::Pdf | Self::Code | Self::Markdown)
    }

    /// Whether the body is the fallback: the tag, the name and the facts.
    pub const fn is_fallback(self) -> bool {
        matches!(self, Self::Other | Self::Program)
    }

    /// Whether the body fills the preview in paper rather than sitting centred on the desk.
    pub const fn fills(self) -> bool {
        matches!(self, Self::Code | Self::Markdown)
    }
}

/// Where Flashboard runs, for the words that differ.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Platform {
    /// macOS: Finder, ⌘.
    Mac,
    /// Windows: Explorer, Ctrl.
    Windows,
    /// Linux: the file manager, Ctrl.
    Linux,
}

impl Platform {
    /// The platform this build runs on.
    pub const fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::Mac
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else {
            Self::Linux
        }
    }

    /// "Reveal in Finder", "Reveal in Explorer", "Reveal in folder".
    pub const fn reveal(self) -> &'static str {
        match self {
            Self::Mac => "Reveal in Finder",
            Self::Windows => "Reveal in Explorer",
            Self::Linux => "Reveal in folder",
        }
    }

    /// The key text for `keys` ("Mod", "Shift", "Enter" and a letter): "⌘⇧R" on a Mac,
    /// "Ctrl Shift R" elsewhere.
    pub fn keys(self, keys: &[&str]) -> String {
        let mac = self == Self::Mac;
        let word = |k: &str| match (k, mac) {
            ("Mod", true) => "⌘".to_owned(),
            ("Mod", false) => "Ctrl".to_owned(),
            ("Shift", true) => "⇧".to_owned(),
            ("Enter", _) => "↵".to_owned(),
            (k, _) => k.to_owned(),
        };
        keys.iter().map(|k| word(k)).collect::<Vec<_>>().join(if mac { "" } else { " " })
    }
}

/// What is known about a file beyond its name: filled in by a background read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// The format's name for the bar ("PNG", "WebM", "Figma file"); the kind's when none.
    pub format: Option<Arc<str>>,
    /// Its size.
    pub size: Option<Bytes>,
    /// Pixels, for pictures and video.
    pub dimensions: Option<(u32, u32)>,
    /// Seconds, for video and audio.
    pub seconds: Option<f32>,
    /// Pages, for a PDF.
    pub pages: Option<u32>,
    /// Lines, for text.
    pub lines: Option<u32>,
    /// When it was added, in words ("Today, 2:24 PM"), when known.
    pub added: Option<Arc<str>>,
    /// Where it is, in the words the person knows ("~/.local/…"), when not simply its path.
    pub location: Option<Arc<str>>,
}

/// One file in a preview's set.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// Its name ("appearance-dark.png").
    pub name: Arc<str>,
    /// Where it is on disk.
    pub path: Arc<Path>,
    /// What it is.
    pub kind: Kind,
    /// What is known about it.
    pub facts: Facts,
    /// A line saying why it can't be read ("Couldn't read this PDF. …"), once a read failed.
    pub broken: Option<Arc<str>>,
    /// How it was sent ("As a path. Claude can open it with its tools."), for an attachment.
    pub sent: Option<Arc<str>>,
}

impl Item {
    /// An item for the file at `path`, its kind from its name and `mode`.
    pub fn new(path: impl Into<Arc<Path>>, mode: Option<u32>) -> Self {
        let path: Arc<Path> = path.into();
        let name: Arc<str> = Arc::from(path.file_name().map_or_else(|| path.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned()));
        let kind = kind_of(&name, mode);
        Self { name, path, kind, facts: Facts::default(), broken: None, sent: None }
    }

    /// The file's tag in strips and the fallback: its extension in capitals, up to four
    /// letters, else FILE. A paste is "¶", as in the tray.
    pub fn tag(&self) -> String {
        if &*self.name == super::attachment::PASTED {
            return "¶".to_owned();
        }
        match extension(&self.name) {
            Some(ext) if ext.len() <= 4 => ext.to_ascii_uppercase(),
            _ => "FILE".to_owned(),
        }
    }

    /// The bar's second line: "PNG · 1440 × 900 · 212 KB", "WebM · 0:06 · 1280 × 800 · 1.1 MB",
    /// "PDF · 14 pages · 2.4 MB", "CSS · 29 lines · 4 KB".
    pub fn meta(&self) -> String {
        let f = &self.facts;
        let mut parts: Vec<String> = vec![f.format.as_deref().map_or_else(|| self.tag(), str::to_owned)];
        if let Some(s) = f.seconds {
            parts.push(timecode(s));
        }
        if let Some((w, h)) = f.dimensions {
            parts.push(format!("{w} × {h}"));
        }
        if let Some(p) = f.pages {
            parts.push(if p == 1 { "1 page".to_owned() } else { format!("{p} pages") });
        }
        if let Some(l) = f.lines {
            parts.push(if l == 1 { "1 line".to_owned() } else { format!("{l} lines") });
        }
        if let Some(size) = f.size {
            parts.push(size.to_string());
        }
        parts.join(" · ")
    }

    /// The chip's second line for a sent attachment: "14 pages · 2.4 MB", "0:38 · 18 MB · sent
    /// as a path", "0:48 · sent as a path" (a recording's size is left out).
    pub fn chip_meta(&self) -> String {
        let f = &self.facts;
        let mut parts: Vec<String> = Vec::new();
        if let Some(s) = f.seconds {
            parts.push(timecode(s));
        }
        if let Some(p) = f.pages {
            parts.push(if p == 1 { "1 page".to_owned() } else { format!("{p} pages") });
        }
        match (f.lines, f.size) {
            // A paste reads by its length, as in the tray ("84 lines").
            (Some(l), _) if &*self.name == super::attachment::PASTED => parts.push(if l == 1 { "1 line".to_owned() } else { format!("{l} lines") }),
            (_, Some(size)) if self.kind != Kind::Audio => parts.push(size.to_string()),
            _ => {}
        }
        if self.sent.is_some() {
            parts.push("sent as a path".to_owned());
        }
        parts.join(" · ")
    }

    /// The fallback's line on why there is no preview.
    pub fn why_not(&self) -> String {
        match (self.kind, &self.broken) {
            (_, Some(line)) => line.to_string(),
            (Kind::Program, _) => "Flashboard doesn't open programs. Reveal it and run it yourself if you trust where it came from.".to_owned(),
            _ => "Flashboard can't preview this kind of file.".to_owned(),
        }
    }

    /// Whether Open in default app is offered: never for a program.
    pub fn can_open(&self) -> bool {
        self.kind != Kind::Program
    }
}

/// "0:06", "1:05", "1:02:03".
pub fn timecode(seconds: f32) -> String {
    let total = seconds.max(0.0).round() as u64;
    let (h, m, s) = (total / 3600, total % 3600 / 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// How far an image or a PDF is zoomed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Zoom {
    /// Fit to the body (an image never past 100%; a PDF to the width).
    Fit,
    /// A percentage: 100 is the file's own size.
    Percent(u16),
}

impl Zoom {
    /// The steps zoom moves through.
    const STEPS: [u16; 9] = [25, 50, 75, 100, 125, 150, 200, 300, 400];

    /// One step in; from Fit it goes to the first step above 100%.
    pub fn in_(self) -> Self {
        let now = self.percent_or(100);
        Self::Percent(Self::STEPS.iter().copied().find(|s| *s > now).unwrap_or(400))
    }

    /// One step out.
    pub fn out(self) -> Self {
        let now = self.percent_or(100);
        Self::Percent(Self::STEPS.iter().rev().copied().find(|s| *s < now).unwrap_or(25))
    }

    /// The percentage, with `fit` standing for Fit.
    pub fn percent_or(self, fit: u16) -> u16 {
        match self {
            Self::Fit => fit,
            Self::Percent(p) => p,
        }
    }
}

/// What Space does in the preview.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SpaceDoes {
    /// Plays or pauses (video, audio).
    Play,
    /// Closes the preview, as Quick Look does.
    Close,
}

/// How the Markdown file is shown.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum MarkdownView {
    /// Rendered in the reading column.
    #[default]
    Rendered,
    /// The text as written.
    Source,
}

/// One open preview: the set it steps through (the message's attachments or the reply's
/// media), the current index, and the kind's own state. Stepping never leaves the set.
#[derive(Clone, Debug)]
pub struct Preview {
    items: Vec<Item>,
    index: usize,
    /// Zoom of an image or a PDF.
    pub zoom: Zoom,
    /// Whether video or audio is playing.
    pub playing: bool,
    /// The playing position in seconds.
    pub at: f32,
    /// Whether code wraps.
    pub wrap: bool,
    /// Rendered or source, for Markdown.
    pub markdown: MarkdownView,
}

/// How far ⇧← and ⇧→ seek, in seconds.
pub const SEEK: f32 = 5.0;

impl Preview {
    /// A preview of `items` open at `index` (clamped). Empty sets have no preview.
    pub fn open(items: Vec<Item>, index: usize) -> Option<Self> {
        let index = index.min(items.len().checked_sub(1)?);
        Some(Self { items, index, zoom: Zoom::Fit, playing: false, at: 0.0, wrap: false, markdown: MarkdownView::Rendered })
    }

    /// The set.
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// The current place in the set (from 0).
    pub fn index(&self) -> usize {
        self.index
    }

    /// The current file.
    pub fn current(&self) -> &Item {
        // `open` guarantees a non-empty set and a valid index; `step` keeps both.
        &self.items[self.index]
    }

    /// Updates what is known about the file at `index` (a background read finished): its
    /// facts, its kind (reading may change it: an executable bit makes a program, UTF-8 text
    /// makes code) and why it can't be read.
    pub fn learned(&mut self, index: usize, facts: Facts, kind: Kind, broken: Option<Arc<str>>) {
        if let Some(item) = self.items.get_mut(index) {
            item.kind = kind;
            item.facts = facts;
            item.broken = broken;
        }
    }

    /// "2 of 6", or none for a set of one.
    pub fn place(&self) -> Option<String> {
        (self.items.len() > 1).then(|| format!("{} of {}", self.index + 1, self.items.len()))
    }

    /// Moves `by` places, stopping at the ends. Returns whether it moved; the kind's own state
    /// starts over on a new file.
    pub fn step(&mut self, by: isize) -> bool {
        let next = self.index.saturating_add_signed(by).min(self.items.len() - 1);
        if next == self.index {
            return false;
        }
        self.index = next;
        self.zoom = Zoom::Fit;
        self.playing = false;
        self.at = 0.0;
        self.markdown = MarkdownView::Rendered;
        true
    }

    /// Jumps to `index` of the set.
    pub fn go(&mut self, index: usize) -> bool {
        let by = index.min(self.items.len() - 1) as isize - self.index as isize;
        self.step(by)
    }

    /// What Space does for the current kind.
    pub fn space(&self) -> SpaceDoes {
        if matches!(self.current().kind, Kind::Video | Kind::Audio) {
            SpaceDoes::Play
        } else {
            SpaceDoes::Close
        }
    }

    /// Plays or pauses; at the end it starts over.
    pub fn toggle_play(&mut self) {
        if !self.playing && self.current().facts.seconds.is_some_and(|d| self.at >= d) {
            self.at = 0.0;
        }
        self.playing = !self.playing;
    }

    /// Moves the position by `by` seconds, within the file's length.
    pub fn seek_by(&mut self, by: f32) {
        self.seek_to(self.at + by);
    }

    /// Moves the position to `seconds`, within the file's length.
    pub fn seek_to(&mut self, seconds: f32) {
        let end = self.current().facts.seconds.unwrap_or(0.0);
        self.at = seconds.clamp(0.0, end);
        if self.at >= end {
            self.playing = false;
        }
    }

    /// The playing position as a share of the length, 0 to 1.
    pub fn progress(&self) -> f32 {
        self.current().facts.seconds.filter(|d| *d > 0.0).map_or(0.0, |d| (self.at / d).clamp(0.0, 1.0))
    }

    /// The foot's right-hand hint for the current kind.
    pub fn hint(&self, platform: Platform) -> Option<String> {
        match self.current().kind {
            Kind::Video => Some("Space play · ⇧← ⇧→ 5 s · M sound".to_owned()),
            Kind::Audio => Some("Space play · ⇧← ⇧→ 5 s".to_owned()),
            Kind::Image => Some("+ − 0".to_owned()),
            Kind::Code => Some(format!("{} find", platform.keys(&["Mod", "F"]))),
            _ => None,
        }
    }
}

/// One of the three tones code is drawn in, as the design sets them.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tone {
    /// Names: ink.
    Name,
    /// Values: muted.
    Value,
    /// Punctuation: faint.
    Punct,
    /// Comments: faint, italic.
    Comment,
    /// Selectors and keywords: ink at 600.
    Strong,
}

/// One line of code as spans of one tone each, from a small token pass: comments, `name: value`
/// and `name = value` pairs, everything else strong (selectors, keywords, braces).
pub fn tones(line: &str) -> Vec<(Tone, &str)> {
    let trimmed = line.trim_start();
    if trimmed.starts_with("/*") || trimmed.starts_with("//") || trimmed.starts_with('#') && !trimmed.starts_with("#[") && !trimmed.starts_with("#!") {
        return vec![(Tone::Comment, line)];
    }
    let indent = line.len() - trimmed.len();
    let (lead, rest) = line.split_at(indent);
    let pair = rest
        .find([':', '='])
        .filter(|&at| at > 0 && rest[..at].trim_end().chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_' || c == '.' || c == '"') && !rest.ends_with('{'));
    match pair {
        Some(at) => {
            let name_end = rest[..at].trim_end().len();
            let sep_end = at + rest[at..].chars().take_while(|c| *c == ':' || *c == '=' || *c == ' ').map(char::len_utf8).sum::<usize>();
            let mut out = Vec::with_capacity(4);
            if !lead.is_empty() {
                out.push((Tone::Name, lead));
            }
            out.push((Tone::Name, &rest[..name_end]));
            out.push((Tone::Punct, &rest[name_end..sep_end]));
            if sep_end < rest.len() {
                out.push((Tone::Value, &rest[sep_end..]));
            }
            out
        }
        None => vec![(Tone::Strong, line)],
    }
}

/// The most lines of a big file shown, and the size past which that applies.
pub const EXCERPT_LINES: usize = 5_000;
/// A text file past this many bytes is shown as an excerpt.
pub const EXCERPT_OVER: u64 = 2_000_000;

/// The text to show for a file of `size` bytes: all of it, or the first [`EXCERPT_LINES`] lines
/// with the line that says so.
pub fn excerpt(text: &str, size: u64) -> (&str, Option<String>) {
    if size <= EXCERPT_OVER {
        return (text, None);
    }
    let end = text.match_indices('\n').nth(EXCERPT_LINES - 1).map_or(text.len(), |(at, _)| at);
    (&text[..end], Some(format!("Showing the first {EXCERPT_LINES} lines of a {} file.", Bytes(size))))
}

/// A picture or video the reply mentions: a Markdown image, or a path to a media file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MediaRef {
    /// The path or address as the reply wrote it.
    pub target: String,
    /// The Markdown image's alt text, when it had one.
    pub alt: Option<String>,
    /// Where in the text the mention ends (a byte offset), so the picture goes after it.
    pub ends: usize,
}

impl MediaRef {
    /// Whether it points at the web (not fetched until Load image).
    pub fn is_web(&self) -> bool {
        self.target.starts_with("http://") || self.target.starts_with("https://")
    }
}

/// `text` without the lines that only point at pictures or videos (they are drawn under the
/// reply, so the line would show a second time as bare text).
pub fn without_media_lines(text: &str) -> String {
    let only_media = |line: &str| {
        let mut rest = line.trim_start();
        if rest.is_empty() {
            return false;
        }
        while !rest.is_empty() {
            if rest.starts_with("![") {
                match image_at(rest) {
                    Some((_, _, ends)) => rest = rest[ends..].trim_start(),
                    None => return false,
                }
            } else {
                let word_end = rest.find(char::is_whitespace).unwrap_or(rest.len());
                if mentions(&rest[..word_end]).is_empty() {
                    return false;
                }
                rest = rest[word_end..].trim_start();
            }
        }
        true
    };
    let kept: Vec<&str> = text.lines().filter(|line| !only_media(line)).collect();
    kept.join("\n")
}

/// The pictures and videos `text` mentions, in order and without repeats: `![alt](target)` and
/// bare paths (with a `/`, `~` or `./`) to an image or video file.
pub fn mentions(text: &str) -> Vec<MediaRef> {
    let mut found: Vec<MediaRef> = Vec::new();
    let add = |found: &mut Vec<MediaRef>, target: &str, alt: Option<String>, ends: usize| {
        if !found.iter().any(|m| m.target == target) {
            found.push(MediaRef { target: target.to_owned(), alt, ends });
        }
    };
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        let Some(open) = rest.find("![") else { break };
        let from = at + open;
        if let Some((alt, target, ends)) = image_at(&text[from..]) {
            add(&mut found, &target, (!alt.is_empty()).then_some(alt), from + ends);
            at = from + ends;
        } else {
            at = from + 2;
        }
    }
    let mut offset = 0;
    for word in text.split_inclusive(|c: char| c.is_whitespace() || c == '`' || c == '(' || c == ')') {
        offset += word.len();
        let token = word.trim_matches(|c: char| c.is_whitespace() || "`()[]<>\"',;:".contains(c)).trim_end_matches('.');
        let pathy = token.contains('/') || token.starts_with('~');
        let media = matches!(kind_of(token, Some(0)), Kind::Image | Kind::Video);
        let inside_image = found.iter().any(|m| m.target == token);
        if pathy && media && !inside_image && !token.starts_with("http") && !token.contains("](") {
            add(&mut found, token, None, offset);
        }
    }
    found.sort_by_key(|m| m.ends);
    found
}

/// `![alt](target)` at the start of `s`: the alt, the target and the length matched.
fn image_at(s: &str) -> Option<(String, String, usize)> {
    let body = s.strip_prefix("![")?;
    let close = body.find("](")?;
    let alt = &body[..close];
    if alt.contains('\n') {
        return None;
    }
    let after = &body[close + 2..];
    let end = after.find(')')?;
    let target = after[..end].split_whitespace().next()?;
    Some((alt.to_owned(), target.to_owned(), 2 + close + 2 + end + 1))
}

/// How many tiles a row of pictures shows before the last says "+n".
pub const ROW_TILES: usize = 6;

/// The tile row's last tile: "+3", when more than [`ROW_TILES`] pictures are in the row (the
/// sixth tile says +n and opens the preview at the seventh).
pub fn overflow(count: usize) -> Option<(usize, String)> {
    (count > ROW_TILES).then(|| (ROW_TILES, format!("+{}", count - ROW_TILES + 1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str) -> Item {
        Item::new(Arc::<Path>::from(Path::new(name)), Some(0o644))
    }

    #[test]
    fn every_extension_in_the_design_maps_to_its_kind() {
        let table: [(&[&str], Kind); 6] = [
            (&["png", "jpg", "gif", "webp", "svg", "avif", "heic"], Kind::Image),
            (&["mp4", "mov", "webm", "m4v"], Kind::Video),
            (&["mp3", "m4a", "wav", "ogg", "flac"], Kind::Audio),
            (&["pdf"], Kind::Pdf),
            (&["md", "markdown"], Kind::Markdown),
            (&["fig", "zip", "docx"], Kind::Other),
        ];
        for (exts, kind) in table {
            for e in exts {
                assert_eq!(kind_of(&format!("file.{}", e.to_uppercase()), Some(0o644)), kind, "{e}");
            }
        }
        assert_eq!(kind_of("theme-tokens.css", None), Kind::Code);
        assert_eq!(kind_of("Makefile", None), Kind::Code);
    }

    #[test]
    fn programs_are_found_by_name_or_mode_and_never_opened() {
        for name in ["setup.exe", "a.MSI", "X.app", "x.dmg", "x.pkg", "x.bat", "x.cmd", "x.ps1", "x.command", "tool.AppImage"] {
            assert_eq!(kind_of(name, Some(0o644)), Kind::Program, "{name}");
        }
        assert_eq!(kind_of("run-me", Some(0o755)), Kind::Program);
        assert_eq!(kind_of("notes.txt", Some(0o644)), Kind::Code);
        assert!(!item("x.exe").can_open());
        assert!(item("x.exe").why_not().starts_with("Flashboard doesn't open programs."));
        assert!(item("a.fig").can_open());
    }

    #[test]
    fn the_bar_reads_like_the_design() {
        let mut it = item("appearance-dark.png");
        it.facts = Facts { format: Some("PNG".into()), size: Some(Bytes(212_000)), dimensions: Some((1440, 900)), ..Facts::default() };
        assert_eq!(it.meta(), "PNG · 1440 × 900 · 212 KB");
        let mut v = item("a.webm");
        v.facts = Facts { format: Some("WebM".into()), size: Some(Bytes(1_100_000)), dimensions: Some((1280, 800)), seconds: Some(6.0), ..Facts::default() };
        assert_eq!(v.meta(), "WebM · 0:06 · 1280 × 800 · 1.1 MB");
        let mut p = item("ui-spec.pdf");
        p.facts = Facts { format: Some("PDF".into()), size: Some(Bytes(2_400_000)), pages: Some(14), ..Facts::default() };
        assert_eq!(p.meta(), "PDF · 14 pages · 2.4 MB");
        assert_eq!(item("Appearance.fig").tag(), "FIG");
        assert_eq!(item("x.longext").tag(), "FILE");
        assert_eq!(timecode(65.0), "1:05");
        assert_eq!(timecode(3723.0), "1:02:03");
    }

    #[test]
    fn a_sent_chip_says_how_it_travelled() {
        let mut v = item("a.mp4");
        v.facts = Facts { seconds: Some(38.0), size: Some(Bytes(18_000_000)), ..Facts::default() };
        v.sent = Some("As a path.".into());
        assert_eq!(v.chip_meta(), "0:38 · 18 MB · sent as a path");
        let mut a = item("a.m4a");
        a.facts = Facts { seconds: Some(48.0), size: Some(Bytes(760_000)), ..Facts::default() };
        a.sent = Some("As a path.".into());
        assert_eq!(a.chip_meta(), "0:48 · sent as a path");
        let mut p = item("a.pdf");
        p.facts = Facts { pages: Some(14), size: Some(Bytes(2_400_000)), ..Facts::default() };
        assert_eq!(p.chip_meta(), "14 pages · 2.4 MB");
    }

    #[test]
    fn a_sent_paste_reads_as_in_the_tray() {
        let mut paste = item("paste-1.txt");
        paste.name = super::super::attachment::PASTED.into();
        paste.facts = Facts { lines: Some(84), size: Some(Bytes(3_100)), ..Facts::default() };
        assert_eq!((paste.tag(), paste.chip_meta()), ("¶".to_owned(), "84 lines".to_owned()));
        let mut css = item("theme-tokens.css");
        css.facts = Facts { lines: Some(29), size: Some(Bytes(4_000)), ..Facts::default() };
        assert_eq!((css.tag(), css.chip_meta()), ("CSS".to_owned(), "4 KB".to_owned()));
    }

    #[test]
    fn platform_words_and_keys() {
        assert_eq!(Platform::Mac.reveal(), "Reveal in Finder");
        assert_eq!(Platform::Windows.reveal(), "Reveal in Explorer");
        assert_eq!(Platform::Linux.reveal(), "Reveal in folder");
        assert_eq!(Platform::Mac.keys(&["Mod", "Shift", "R"]), "⌘⇧R");
        assert_eq!(Platform::Linux.keys(&["Mod", "Shift", "R"]), "Ctrl Shift R");
        assert_eq!(Platform::Linux.keys(&["Mod", "Enter"]), "Ctrl ↵");
    }

    #[test]
    fn stepping_never_leaves_the_set() {
        let mut p = Preview::open(vec![item("a.png"), item("b.mp4"), item("c.pdf")], 1).expect("a set");
        assert_eq!(p.place().as_deref(), Some("2 of 3"));
        assert!(p.step(1));
        assert!(!p.step(1), "stops at the end");
        assert_eq!(p.place().as_deref(), Some("3 of 3"));
        assert!(p.step(-5) || p.index() == 0);
        assert_eq!(p.index(), 0);
        assert!(!p.step(-1));
        assert!(p.go(2));
        assert!(Preview::open(Vec::new(), 0).is_none());
        assert_eq!(Preview::open(vec![item("a.png")], 9).map(|p| p.index()), Some(0));
        assert_eq!(Preview::open(vec![item("a.png")], 0).and_then(|p| p.place()), None);
    }

    #[test]
    fn a_new_file_starts_over() {
        let mut p = Preview::open(vec![item("a.png"), item("b.png")], 0).expect("a set");
        p.zoom = p.zoom.in_();
        p.step(1);
        assert_eq!(p.zoom, Zoom::Fit);
    }

    #[test]
    fn space_plays_media_and_closes_the_rest() {
        let mut p = Preview::open(vec![item("a.mp4"), item("b.css")], 0).expect("a set");
        assert_eq!(p.space(), SpaceDoes::Play);
        p.learned(0, Facts { seconds: Some(6.0), ..Facts::default() }, Kind::Video, None);
        p.toggle_play();
        assert!(p.playing);
        p.seek_by(SEEK);
        assert_eq!(p.at, 5.0);
        p.seek_by(SEEK);
        assert_eq!(p.at, 6.0);
        assert!(!p.playing, "stops at the end");
        p.toggle_play();
        assert_eq!((p.at, p.playing), (0.0, true), "starts over");
        p.seek_by(-SEEK);
        assert_eq!(p.at, 0.0);
        p.step(1);
        assert_eq!(p.space(), SpaceDoes::Close);
    }

    #[test]
    fn an_executable_bit_turns_a_file_into_a_program() {
        let mut p = Preview::open(vec![item("run-me")], 0).expect("a set");
        p.learned(0, Facts::default(), kind_of("run-me", Some(0o755)), None);
        assert_eq!(p.current().kind, Kind::Program);
        assert!(!p.current().can_open());
    }

    #[test]
    fn zoom_steps_and_fits() {
        assert_eq!(Zoom::Fit.in_(), Zoom::Percent(125));
        assert_eq!(Zoom::Fit.out(), Zoom::Percent(75));
        assert_eq!(Zoom::Percent(400).in_(), Zoom::Percent(400));
        assert_eq!(Zoom::Percent(25).out(), Zoom::Percent(25));
    }

    #[test]
    fn code_has_three_tones_and_strong_selectors() {
        assert_eq!(tones("/* Waffle tokens */"), vec![(Tone::Comment, "/* Waffle tokens */")]);
        assert_eq!(tones("  --paper: #faf8f4;"), vec![(Tone::Name, "  "), (Tone::Name, "--paper"), (Tone::Punct, ": "), (Tone::Value, "#faf8f4;")]);
        assert_eq!(tones(":root {"), vec![(Tone::Strong, ":root {")]);
        assert_eq!(tones("}"), vec![(Tone::Strong, "}")]);
        assert_eq!(tones("let x = 1;")[0].0, Tone::Strong, "a keyword line");
    }

    #[test]
    fn a_big_file_is_an_excerpt() {
        let text = "a\n".repeat(6_000);
        assert_eq!(excerpt(&text, 100), (text.as_str(), None));
        let (head, note) = excerpt(&text, 3_000_000);
        assert_eq!(head.lines().count(), EXCERPT_LINES);
        assert_eq!(note.as_deref(), Some("Showing the first 5000 lines of a 3 MB file."));
    }

    #[test]
    fn a_reply_names_its_media() {
        let text = "Here it is ![dark](shots/appearance-dark.png) and the run at `/tmp/run/appearance-switch.webm`. See https://x.dev/a.png too and notes.txt.";
        let found = mentions(text);
        let targets: Vec<_> = found.iter().map(|m| m.target.as_str()).collect();
        assert_eq!(targets, ["shots/appearance-dark.png", "/tmp/run/appearance-switch.webm"]);
        assert_eq!(found[0].alt.as_deref(), Some("dark"));
        assert!(text[..found[0].ends].ends_with("png)"));
        assert!(mentions("![w](https://x.dev/a.png)")[0].is_web());
        assert!(mentions("no media here, only readme.png without a slash").is_empty());
        assert_eq!(mentions("a ![x](p/a.png) b p/a.png").len(), 1, "no repeats");
    }

    #[test]
    fn a_row_says_plus_n_from_the_sixth() {
        assert_eq!(overflow(6), None);
        assert_eq!(overflow(8), Some((6, "+3".to_owned())));
    }

    #[test]
    fn a_line_of_only_pictures_is_not_shown_as_text() {
        let text = "Here it is.\n\n![a](/tmp/a.png) ![b](/tmp/b.webm)\n\nDone.";
        assert_eq!(without_media_lines(text), "Here it is.\n\n\nDone.");
        assert_eq!(without_media_lines("See /tmp/a.png for it"), "See /tmp/a.png for it");
    }
}
