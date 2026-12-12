//! Attachments: what a message carries (images, PDFs, text and code, pasted text, files
//! referenced in the working folder), the limits on them, the refusals a chip says in place,
//! and the tray of pending attachments that guards them until the message is sent.
//!
//! Pure: sizes and kinds come in as values ([`Probe`]); reading the disk happens behind
//! [`Reader`], on a background thread, never here.
//!
//! The rule the design settles on ("Media & attachments"): any file attaches. How it travels
//! is [`Delivery`]: images, text and PDFs up to the limit are read into the message; anything
//! else, anything bigger and every folder is copied into the session's folder and sent as a
//! path. Only a file that is gone or can't be opened (or the 11th) is refused; a refused file
//! says why in its own chip, is left out of the message, and never blocks Send.

use std::fmt;
use std::sync::Arc;

/// What is read into the message rather than sent as a path, in the drop veil's words.
const READ_INTO_MESSAGE: &str = "images, text, code and PDFs are read";

/// A size in bytes, shown the way Finder does (1 KB = 1,000 bytes): "840 B", "4 KB",
/// "1.2 MB", "212 MB".
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Bytes(pub u64);

/// What a paste is called on its chip, in the tray and on the message that carried it.
pub const PASTED: &str = "Pasted text";

impl Bytes {
    /// `n` megabytes.
    pub const fn mb(n: u64) -> Self {
        Self(n * 1_000_000)
    }

    /// The sum of two sizes, saturating.
    pub const fn plus(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }
}

impl fmt::Display for Bytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
        if self.0 < 1_000 {
            return write!(f, "{} B", self.0);
        }
        let b = u128::from(self.0);
        // Integer arithmetic in tenths, so 1,249,999 bytes reads 1.2 MB and never 1.3 MB.
        let mut unit = 0;
        let mut scale = 1_000u128;
        while unit + 1 < UNITS.len() && (b + scale / 2) / scale >= 1_000 {
            unit += 1;
            scale *= 1_000;
        }
        let tenths = (b * 10 + scale / 2) / scale;
        if unit == 0 || tenths >= 100 || tenths.is_multiple_of(10) {
            write!(f, "{} {}", (tenths + 5) / 10, UNITS[unit])
        } else {
            write!(f, "{}.{} {}", tenths / 10, tenths % 10, UNITS[unit])
        }
    }
}

/// How much one message may carry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Limits {
    /// The largest file read into the message: 20 MB. Bigger files are sent as a path.
    pub max_size: Bytes,
    /// Attachments in one message: 10.
    pub max_count: usize,
}

impl Limits {
    /// The design's limits: 20 MB a file, 10 at a time.
    pub const DEFAULT: Self = Self { max_size: Bytes::mb(20), max_count: 10 };

    /// The drop veil's line: "Any file · 10 at a time · images, text, code and PDFs are read".
    pub fn describe(&self) -> String {
        format!("Any file · {} at a time · {READ_INTO_MESSAGE}", self.max_count)
    }

    /// The + menu's line for uploads: "Any file · up to 10 at a time".
    pub fn upload_detail(&self) -> String {
        format!("Any file · up to {} at a time", self.max_count)
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// What an attachment holds, which decides how it is drawn and whether a model can read it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Content {
    /// A PNG, JPEG, GIF or WebP: a thumbnail, and only models that see images take it.
    Image,
    /// A PDF.
    Pdf,
    /// Text or code.
    Text,
    /// Text pasted from the clipboard, counted in lines.
    Pasted {
        /// Lines in the paste.
        lines: u32,
    },
    /// A file in the working folder, pointed at by path: nothing is copied.
    Reference,
    /// A folder: copied into the session's folder and sent as a path.
    Folder,
    /// A video (mp4, mov, webm, m4v): a poster frame in the chip, sent as a path.
    Video,
    /// Something else: audio, archives, design files, binaries.
    Other,
}

impl Content {
    /// What a file's name says it holds, before it has been read: images and PDFs by their
    /// extension, everything else as text until [`Probe`] says otherwise.
    pub fn guess(name: &str) -> Self {
        match extension(name).as_deref() {
            Some("png" | "jpg" | "jpeg" | "gif" | "webp") => Self::Image,
            Some("pdf") => Self::Pdf,
            Some("mp4" | "mov" | "webm" | "m4v") => Self::Video,
            _ => Self::Text,
        }
    }

    /// What `probe` shows a file named `name` holds.
    pub fn of(name: &str, probe: &Probe) -> Self {
        if probe.folder {
            return Self::Folder;
        }
        match Self::guess(name) {
            Self::Text if !probe.text => Self::Other,
            known => known,
        }
    }

    /// Whether it can be read into the message (text of any kind, images, PDFs), size allowing.
    pub fn readable(self) -> bool {
        !matches!(self, Self::Folder | Self::Other | Self::Video)
    }
}

/// How an attachment travels with the message.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Delivery {
    /// Read into the message (images, text, code, PDFs up to the limit).
    Read,
    /// Copied into the session's folder and sent as a path the agent opens with its tools.
    Path,
}

impl Delivery {
    /// How a file of `content` and `size` travels: the one rule. Pastes are always read; a
    /// reference points into the working folder and is never copied, so it reads as itself.
    pub fn of(content: Content, size: Bytes, limits: &Limits) -> Self {
        if content.readable() && size <= limits.max_size {
            Self::Read
        } else {
            Self::Path
        }
    }
}

/// What a background read found about a file: its size, whether it is a folder, and whether
/// its first bytes are text (UTF-8 with no NUL).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Probe {
    /// The file's size.
    pub size: Bytes,
    /// A folder, not a file.
    pub folder: bool,
    /// Its first few kilobytes read as text.
    pub text: bool,
}

/// Why a read failed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadError {
    /// The file is gone (moved or deleted).
    Missing,
    /// The file is there but couldn't be opened (permissions, a device, a broken link).
    Unopenable,
}

/// Reads what the tray needs to know about a file, off the UI thread: callers run
/// [`Reader::probe`] on the background executor and hand the result to [`Tray::probed`].
pub trait Reader: Send + Sync + 'static {
    /// Where a file is (a path, for the disk).
    type Location: Send + 'static;

    /// The file's size, kind and whether it is text. Never blocks on more than the first few
    /// kilobytes.
    fn probe(&self, at: &Self::Location) -> Result<Probe, ReadError>;
}

/// Why an attachment can't be sent, said in its own chip.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    /// Past the count limit.
    TooMany {
        /// The limit.
        limit: usize,
    },
    /// Moved or deleted since it was added.
    Gone,
    /// There, but it couldn't be opened.
    Unopenable,
}

impl Refusal {
    /// The chip's second line: "Moved or deleted, remove to send".
    pub fn sentence(&self) -> String {
        match self {
            Self::TooMany { limit } => format!("Over {limit} at a time, remove to send"),
            Self::Gone => "Moved or deleted, remove to send".to_owned(),
            Self::Unopenable => "Couldn't open it, remove to send".to_owned(),
        }
    }
}

/// Where an attachment is on its way into the message.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum State {
    /// Being read.
    Reading,
    /// Ready to send.
    Ready,
    /// Can't be sent, and says why.
    Refused(Refusal),
}

/// An attachment's identity in its tray; it lasts until the attachment is removed or sent.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct AttachmentId(pub u32);

/// One attachment: a file, an image, a paste or a reference.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Attachment {
    /// Its identity in the tray.
    pub id: AttachmentId,
    /// The file name ("settings-dark.png"), or "Pasted text".
    pub name: Arc<str>,
    /// What it holds.
    pub content: Content,
    /// Its size, once known.
    pub size: Option<Bytes>,
    /// How it travels (decided once it has been probed).
    pub delivery: Delivery,
    /// Where it is on its way.
    pub state: State,
}

impl Attachment {
    /// The type tag drawn in place of a thumbnail: the extension in capitals ("PDF", "CSS"),
    /// "¶" for a paste, "@" for a reference, "DIR" for a folder. Images have none: they show
    /// a thumbnail.
    pub fn tag(&self) -> Option<String> {
        match self.content {
            Content::Image | Content::Video => None,
            Content::Pasted { .. } => Some("¶".to_owned()),
            Content::Reference => Some("@".to_owned()),
            Content::Folder => Some("DIR".to_owned()),
            Content::Text | Content::Pdf | Content::Other => Some(match extension(&self.name) {
                Some(ext) if ext.len() <= 4 => ext.to_ascii_uppercase(),
                _ if self.content == Content::Text => "TXT".to_owned(),
                _ => "FILE".to_owned(),
            }),
        }
    }

    /// The short tag shown when a picture (image or video) cannot draw its thumbnail (e.g. a
    /// refused image or a video with no poster frame): its extension in capitals, else IMG/VID.
    pub fn fallback_tag(&self) -> String {
        if let Some(tag) = self.tag() {
            return tag;
        }
        match extension(&self.name) {
            Some(ext) if ext.len() <= 4 => ext.to_ascii_uppercase(),
            _ if self.content == Content::Video => "VID".to_owned(),
            _ => "IMG".to_owned(),
        }
    }

    /// The chip's second line: the size, "84 lines", "Reading · 2.4 MB", or the refusal.
    pub fn meta(&self) -> String {
        match (self.state, self.content) {
            (State::Refused(refusal), _) => refusal.sentence(),
            (State::Reading, _) => match self.size {
                Some(size) => format!("Reading · {size}"),
                None => "Reading".to_owned(),
            },
            (State::Ready, Content::Pasted { lines }) => lines_label(lines),
            (State::Ready, Content::Reference) => "In the working folder".to_owned(),
            (State::Ready, Content::Folder) => "Folder · sent as a path".to_owned(),
            (State::Ready, _) => {
                let size = self.size.map(|s| s.to_string()).unwrap_or_default();
                if self.delivery == Delivery::Path {
                    format!("{size} · sent as a path")
                } else {
                    size
                }
            }
        }
    }

    /// A sent image's caption: "settings-dark.png · 1.2 MB".
    pub fn caption(&self) -> String {
        match self.size {
            Some(size) => format!("{} · {size}", self.name),
            None => self.name.to_string(),
        }
    }

    /// Whether it is an image or a video: drawn as a picture, not a tag.
    pub fn picture(&self) -> bool {
        matches!(self.content, Content::Image | Content::Video)
    }

    /// Whether it is refused.
    pub fn refused(&self) -> bool {
        matches!(self.state, State::Refused(_))
    }
}

/// "1 line", "84 lines".
fn lines_label(lines: u32) -> String {
    if lines == 1 {
        "1 line".to_owned()
    } else {
        format!("{lines} lines")
    }
}

/// A file name's extension, lower-cased ("PNG" → "png"); none for "Makefile" or ".env".
fn extension(name: &str) -> Option<String> {
    let (stem, ext) = name.rsplit_once('.')?;
    (!stem.is_empty() && !ext.is_empty()).then(|| ext.to_ascii_lowercase())
}

/// The attachments waiting in the composer: the aggregate that numbers them, applies the
/// limits and decides whether the message may be sent.
#[derive(Clone, Debug, Default)]
pub struct Tray {
    items: Vec<Attachment>,
    next: u32,
    limits: Limits,
}

impl Tray {
    /// An empty tray with `limits`.
    pub fn new(limits: Limits) -> Self {
        Self { items: Vec::new(), next: 0, limits }
    }

    /// The limits it applies.
    pub fn limits(&self) -> &Limits {
        &self.limits
    }

    /// The attachments, in the order they came.
    pub fn items(&self) -> &[Attachment] {
        &self.items
    }

    /// Whether it holds nothing.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Starts a file named `name` on its way in: it reads until [`Tray::probed`], or is refused
    /// at once when the tray is full.
    pub fn begin(&mut self, name: impl Into<Arc<str>>) -> AttachmentId {
        let name = name.into();
        let content = Content::guess(&name);
        let state = if self.counted() >= self.limits.max_count {
            State::Refused(Refusal::TooMany { limit: self.limits.max_count })
        } else {
            State::Reading
        };
        self.push(name, content, None, state)
    }

    /// Adds text pasted from the clipboard: ready at once.
    pub fn paste(&mut self, lines: u32, size: Bytes) -> AttachmentId {
        let state = self.ready_or_full();
        self.push(Arc::from(PASTED), Content::Pasted { lines }, Some(size), state)
    }

    /// Adds a reference to `path` in the working folder: ready at once, nothing copied.
    pub fn reference(&mut self, path: impl Into<Arc<str>>) -> AttachmentId {
        let state = self.ready_or_full();
        self.push(path.into(), Content::Reference, None, state)
    }

    /// Records the size of an attachment still being read (its size is known before its
    /// content is): the chip then says "Reading · 2.4 MB". Returns whether it changed.
    pub fn sized(&mut self, id: AttachmentId, size: Bytes) -> bool {
        match self.items.iter_mut().find(|a| a.id == id && a.state == State::Reading) {
            Some(item) => {
                item.size = Some(size);
                true
            }
            None => false,
        }
    }

    /// Settles a reading attachment with what the background read found. Returns false (and
    /// changes nothing) when `id` is gone or no longer reading, as after a remove.
    pub fn probed(&mut self, id: AttachmentId, result: Result<Probe, ReadError>) -> bool {
        let limits = self.limits;
        let Some(item) = self.items.iter_mut().find(|a| a.id == id && a.state == State::Reading) else {
            return false;
        };
        match result {
            Ok(probe) => {
                item.content = Content::of(&item.name, &probe);
                item.size = (!probe.folder).then_some(probe.size);
                item.delivery = Delivery::of(item.content, probe.size, &limits);
                item.state = State::Ready;
            }
            Err(error) => {
                item.state = State::Refused(match error {
                    ReadError::Missing => Refusal::Gone,
                    ReadError::Unopenable => Refusal::Unopenable,
                });
            }
        }
        true
    }

    /// Marks a ready attachment gone (it moved before sending). Returns whether it changed.
    pub fn gone(&mut self, id: AttachmentId) -> bool {
        match self.items.iter_mut().find(|a| a.id == id && a.state == State::Ready) {
            Some(item) => {
                item.state = State::Refused(Refusal::Gone);
                true
            }
            None => false,
        }
    }

    /// Starts a pasted image named `name` of `size` bytes on its way in while it is staged on
    /// disk: shows "Reading · <size>" until [`Tray::probed`], or is refused at once when full.
    pub fn begin_image(&mut self, name: impl Into<Arc<str>>, size: Bytes) -> AttachmentId {
        let state = if self.is_full() {
            State::Refused(Refusal::TooMany { limit: self.limits.max_count })
        } else {
            State::Reading
        };
        self.push(name.into(), Content::Image, Some(size), state)
    }

    /// Takes an attachment out. Returns whether it was there. A refusal for the count limit
    /// moves to the next one in line once there is room.
    pub fn remove(&mut self, id: AttachmentId) -> bool {
        self.remove_admitting(id).0
    }

    /// Takes an attachment out, returning whether it was there and the IDs of any files that
    /// moved from [`Refusal::TooMany`] back into [`State::Reading`] and must be probed.
    pub fn remove_admitting(&mut self, id: AttachmentId) -> (bool, Vec<AttachmentId>) {
        let before = self.items.len();
        self.items.retain(|a| a.id != id);
        let removed = self.items.len() != before;
        let admitted = if removed { self.admit_waiting() } else { Vec::new() };
        (removed, admitted)
    }

    /// Attachments that will be left out of the message (refused).
    pub fn left_out(&self) -> usize {
        self.items.iter().filter(|a| a.refused()).count()
    }

    /// The line under the tray when something is refused: "2 files can't be sent and will be
    /// left out. Send still works with the rest."
    pub fn left_out_line(&self) -> Option<String> {
        let refused = self.left_out();
        (refused > 0).then(|| super::outcomes::refusals(refused, self.sendable()))
    }

    /// What can go: the attachments that are not refused.
    fn sendable(&self) -> usize {
        self.items.iter().filter(|a| !a.refused()).count()
    }

    /// Whether at least one attachment is not refused (and can be sent).
    pub fn has_sendable(&self) -> bool {
        self.sendable() > 0
    }

    /// Whether the tray has already reached its attachment count limit.
    pub fn is_full(&self) -> bool {
        self.counted() >= self.limits.max_count
    }

    /// Whether anything is still being read.
    pub fn reading(&self) -> bool {
        self.items.iter().any(|a| a.state == State::Reading)
    }

    /// Whether the message may go now: nothing still reading, and something to send (a draft
    /// or an attachment that is not refused). Refused files never block it.
    pub fn can_send(&self, has_draft: bool) -> bool {
        !self.reading() && (has_draft || self.sendable() > 0)
    }

    /// Whether an image is on its way in.
    pub fn has_image(&self) -> bool {
        self.items.iter().any(|a| a.content == Content::Image && !a.refused())
    }

    /// The note under the prompt when an image narrows Auto's routing to the providers that
    /// read images: "Images narrow Auto to Claude, Codex, Antigravity".
    pub fn routing_note(&self, image_readers: &[&str]) -> Option<String> {
        (self.has_image() && !image_readers.is_empty()).then(|| format!("Images narrow Auto to {}", image_readers.join(", ")))
    }

    /// Empties the tray into the message being sent, when it may be sent: the refused files
    /// are left out (and dropped with the tray). The tray is left as it was otherwise.
    pub fn take_for_send(&mut self, has_draft: bool) -> Option<Vec<Attachment>> {
        self.can_send(has_draft).then(|| std::mem::take(&mut self.items).into_iter().filter(|a| !a.refused()).collect())
    }

    fn push(&mut self, name: Arc<str>, content: Content, size: Option<Bytes>, state: State) -> AttachmentId {
        let id = AttachmentId(self.next);
        self.next = self.next.wrapping_add(1);
        self.items.push(Attachment { id, name, content, size, delivery: Delivery::Read, state });
        id
    }

    /// Attachments that count against the limit: all but those refused for the count.
    fn counted(&self) -> usize {
        self.items.iter().filter(|a| !matches!(a.state, State::Refused(Refusal::TooMany { .. }))).count()
    }

    fn ready_or_full(&self) -> State {
        if self.counted() >= self.limits.max_count {
            State::Refused(Refusal::TooMany { limit: self.limits.max_count })
        } else {
            State::Ready
        }
    }

    /// Lets waiting attachments in while there is room: a paste or a reference is ready at
    /// once, a file goes back to reading (its caller probes it again). Returns the IDs of
    /// attachments that entered [`State::Reading`].
    fn admit_waiting(&mut self) -> Vec<AttachmentId> {
        let mut reading = Vec::new();
        while self.counted() < self.limits.max_count {
            let Some(item) = self.items.iter_mut().find(|a| matches!(a.state, State::Refused(Refusal::TooMany { .. }))) else {
                break;
            };
            item.state = match item.content {
                Content::Pasted { .. } | Content::Reference => State::Ready,
                _ => {
                    reading.push(item.id);
                    State::Reading
                }
            };
        }
        reading
    }
}

/// Where an attachment's content is, for sending.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Source {
    /// A file picked or dropped.
    File(Arc<std::path::Path>),
    /// Text pasted from the clipboard.
    Pasted(Arc<str>),
    /// A path in the working folder (nothing is copied).
    Reference(Arc<str>),
}

/// An attachment leaving with a message, with where its content is.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Outgoing {
    /// The attachment.
    pub attachment: Attachment,
    /// Its content's place; none for an attachment the view did not add (the samples).
    pub source: Option<Source>,
}

/// Files being dragged over the window: what the drop target counts.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Incoming {
    /// Files in the drag.
    pub files: usize,
    /// Their total size, once known (it is read in the background while the drag goes on).
    pub size: Option<Bytes>,
}

impl Incoming {
    /// The drop target's headline: "3 files · 4.1 MB", "1 file".
    pub fn headline(&self) -> String {
        let files = if self.files == 1 { "1 file".to_owned() } else { format!("{} files", self.files) };
        match self.size {
            Some(size) => format!("{files} · {size}"),
            None => files,
        }
    }

    /// The drop target's second line.
    pub const DETAIL: &'static str = "join this message";

    /// The veil's title over the conversation.
    pub const TITLE: &'static str = "Drop to attach";
}

/// The + menu's choices.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MenuChoice {
    /// Pick files on this computer.
    Upload,
    /// Point the agent at a file in the working folder.
    Reference,
    /// Paste a screenshot or text from the clipboard.
    Paste,
}

impl MenuChoice {
    /// The choices, in the menu's order.
    pub const ALL: [Self; 3] = [Self::Upload, Self::Reference, Self::Paste];

    /// The row's title: "Reference a file in jev-switch…".
    pub fn title(self, folder: &str) -> String {
        match self {
            Self::Upload => "Upload from computer…".to_owned(),
            Self::Reference => format!("Reference a file in {folder}…"),
            Self::Paste => "Paste a screenshot or text".to_owned(),
        }
    }

    /// The row's second line.
    pub fn detail(self, limits: &Limits) -> String {
        match self {
            Self::Upload => limits.upload_detail(),
            Self::Reference => "Points the agent at it; nothing is copied".to_owned(),
            Self::Paste => "From the clipboard, straight into the tray".to_owned(),
        }
    }

    /// The row's key hint, with the platform's command key: "⌘U" on macOS, "Ctrl U" elsewhere.
    pub fn key(self, mac: bool) -> &'static str {
        match (self, mac) {
            (Self::Upload, true) => "⌘U",
            (Self::Upload, false) => "Ctrl U",
            (Self::Reference, _) => "@",
            (Self::Paste, true) => "⌘V",
            (Self::Paste, false) => "Ctrl V",
        }
    }
}

/// Line count at or above which pasted text becomes an attachment chip when the tray has room.
pub const LONG_PASTE_LINES: usize = 30;
/// Byte count at or above which pasted text becomes an attachment chip when the tray has room.
pub const LONG_PASTE_BYTES: usize = 2_500;

/// Whether `text` pasted into the composer is long enough to become a `Pasted text` chip
/// (keeping the message box readable) rather than inline text.
pub fn is_long_paste(text: &str) -> bool {
    !text.trim().is_empty() && (text.len() >= LONG_PASTE_BYTES || text.lines().count() >= LONG_PASTE_LINES)
}

/// Parses a clipboard `text/uri-list` or newline-separated `file://` URI list into filesystem
/// path strings. Returns `Some` only when there is at least one URI and every non-empty,
/// non-comment line is a valid `file://` URI.
pub fn parse_file_uri_list(text: &str) -> Option<Vec<String>> {
    let mut paths = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let rest = trimmed.strip_prefix("file://")?;
        let rest = rest.strip_prefix("localhost").unwrap_or(rest);
        if !rest.starts_with('/') {
            return None;
        }
        let decoded = percent_decode(rest)?;
        // Windows file URIs look like `file:///C:/Users/...` -> `C:/Users/...`.
        let path = match decoded.as_bytes() {
            [b'/', drive, b':', b'/', ..] if drive.is_ascii_alphabetic() => decoded[1..].to_owned(),
            _ => decoded,
        };
        paths.push(path);
    }
    (!paths.is_empty()).then_some(paths)
}

/// Decodes `%XX` escapes in a `file://` URI; returns `None` on malformed escapes or non-UTF-8.
fn percent_decode(s: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(s.len());
    let mut iter = s.bytes();
    while let Some(b) = iter.next() {
        if b == b'%' {
            let hi = char::from(iter.next()?).to_digit(16)?;
            let lo = char::from(iter.next()?).to_digit(16)?;
            bytes.push(u8::try_from(hi * 16 + lo).ok()?);
        } else {
            bytes.push(b);
        }
    }
    String::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(size: u64) -> Probe {
        Probe { size: Bytes(size), folder: false, text: true }
    }

    #[test]
    fn sizes_read_like_finder() {
        let cases = [
            (0, "0 B"),
            (840, "840 B"),
            (1_000, "1 KB"),
            (4_096, "4 KB"),
            (18_400, "18 KB"),
            (999_400, "999 KB"),
            (999_600, "1 MB"),
            (1_249_999, "1.2 MB"),
            (1_200_000, "1.2 MB"),
            (2_000_000, "2 MB"),
            (4_100_000, "4.1 MB"),
            (20_000_000, "20 MB"),
            (212_000_000, "212 MB"),
            (3_400_000_000, "3.4 GB"),
        ];
        for (bytes, text) in cases {
            assert_eq!(Bytes(bytes).to_string(), text, "{bytes}");
        }
    }

    #[test]
    fn limits_say_what_a_message_takes() {
        assert_eq!(Limits::DEFAULT.describe(), "Any file · 10 at a time · images, text, code and PDFs are read");
        assert_eq!(MenuChoice::Upload.detail(&Limits::DEFAULT), "Any file · up to 10 at a time");
        assert_eq!(MenuChoice::Reference.title("jev-switch"), "Reference a file in jev-switch…");
        assert_eq!(MenuChoice::Upload.key(true), "⌘U");
        assert_eq!(MenuChoice::Paste.key(false), "Ctrl V");
    }

    #[test]
    fn content_comes_from_the_name_then_the_bytes() {
        assert_eq!(Content::guess("Shot.PNG"), Content::Image);
        assert_eq!(Content::guess("ui-spec.pdf"), Content::Pdf);
        assert_eq!(Content::of("Makefile", &file(10)), Content::Text);
        assert_eq!(Content::of("setup.exe", &Probe { text: false, ..file(10) }), Content::Other);
        assert_eq!(Content::of("build", &Probe { folder: true, ..file(0) }), Content::Folder);
        // An image is an image whatever its first bytes look like.
        assert_eq!(Content::of("a.png", &Probe { text: false, ..file(10) }), Content::Image);
    }

    #[test]
    fn delivery_is_one_function_of_content_and_size() {
        let l = Limits::DEFAULT;
        assert_eq!(Delivery::of(Content::Text, Bytes::mb(20), &l), Delivery::Read);
        assert_eq!(Delivery::of(Content::Pdf, Bytes::mb(21), &l), Delivery::Path);
        assert_eq!(Delivery::of(Content::Image, Bytes::mb(212), &l), Delivery::Path);
        assert_eq!(Delivery::of(Content::Video, Bytes(10), &l), Delivery::Path);
        assert_eq!(Delivery::of(Content::Other, Bytes(10), &l), Delivery::Path);
        assert_eq!(Delivery::of(Content::Folder, Bytes(0), &l), Delivery::Path);
        assert_eq!(Content::guess("clip.MOV"), Content::Video);
    }

    #[test]
    fn a_file_reads_then_settles() {
        let mut tray = Tray::default();
        let id = tray.begin("ui-spec.pdf");
        assert_eq!(tray.items()[0].meta(), "Reading");
        assert_eq!(tray.items()[0].tag().as_deref(), Some("PDF"));
        assert!(tray.sized(id, Bytes(2_400_000)));
        assert_eq!(tray.items()[0].meta(), "Reading · 2.4 MB");
        assert!(!tray.can_send(true), "waits for the read");
        assert!(tray.probed(id, Ok(Probe { text: false, ..file(2_400_000) })));
        assert_eq!(tray.items()[0].state, State::Ready);
        assert_eq!(tray.items()[0].meta(), "2.4 MB");
        assert!(tray.can_send(false));
        assert!(!tray.probed(id, Ok(file(1))), "only a reading attachment settles");
    }

    #[test]
    fn a_big_file_is_sent_as_a_path() {
        let mut tray = Tray::default();
        let ok = tray.begin("theme-tokens.css");
        let big = tray.begin("screen-recording.mov");
        let dir = tray.begin("build");
        tray.probed(ok, Ok(file(4_000)));
        tray.probed(big, Ok(Probe { text: false, ..file(212_000_000) }));
        tray.probed(dir, Ok(Probe { folder: true, ..file(0) }));
        assert_eq!(tray.items()[1].meta(), "212 MB · sent as a path");
        assert_eq!(tray.items()[1].tag(), None, "a video shows its picture");
        assert_eq!(tray.items()[2].meta(), "Folder · sent as a path");
        assert!(tray.left_out_line().is_none());
        assert_eq!(tray.take_for_send(true).unwrap_or_default().len(), 3);
    }

    #[test]
    fn refused_files_are_left_out_and_never_block() {
        let mut tray = Tray::default();
        let ok = tray.begin("a.txt");
        let a = tray.begin("gone.txt");
        let b = tray.begin("locked.txt");
        tray.probed(ok, Ok(file(3)));
        tray.probed(a, Err(ReadError::Missing));
        assert!(tray.reading());
        tray.probed(b, Err(ReadError::Unopenable));
        assert!(tray.can_send(false));
        assert_eq!(tray.left_out_line().as_deref(), Some("2 files can't be sent and will be left out. Send still works with the rest."));
        let sent = tray.take_for_send(false).unwrap_or_default();
        assert_eq!(sent.len(), 1);
        assert!(tray.is_empty());
        let mut only = Tray::default();
        let x = only.begin("x");
        only.probed(x, Err(ReadError::Missing));
        assert_eq!(only.left_out_line().as_deref(), Some("1 file can't be sent and will be left out. Send still works with your message."));
        assert!(!only.can_send(false), "nothing to send");
        assert!(only.can_send(true));
        assert!(only.remove(x));
    }

    #[test]
    fn read_errors_become_refusals() {
        let mut tray = Tray::default();
        let a = tray.begin("gone.txt");
        let b = tray.begin("locked.txt");
        tray.probed(a, Err(ReadError::Missing));
        tray.probed(b, Err(ReadError::Unopenable));
        assert_eq!(tray.items()[0].meta(), "Moved or deleted, remove to send");
        assert_eq!(tray.items()[1].meta(), "Couldn't open it, remove to send");
        let c = tray.begin("ok.txt");
        tray.probed(c, Ok(file(3)));
        assert!(tray.gone(c));
        assert!(!tray.gone(c));
    }

    #[test]
    fn the_eleventh_waits_for_room() {
        let mut tray = Tray::new(Limits { max_count: 2, ..Limits::DEFAULT });
        let a = tray.begin("a.txt");
        tray.begin("b.txt");
        let c = tray.begin("c.txt");
        let d = tray.paste(3, Bytes(30));
        assert_eq!(tray.items()[2].meta(), "Over 2 at a time, remove to send");
        assert_eq!(tray.items()[3].state, State::Refused(Refusal::TooMany { limit: 2 }));
        tray.remove(a);
        assert_eq!(tray.items().iter().find(|x| x.id == c).map(|x| x.state), Some(State::Reading));
        assert!(tray.items().iter().any(|x| x.id == d && x.refused()));
    }

    #[test]
    fn pastes_references_and_captions() {
        let mut tray = Tray::default();
        tray.paste(84, Bytes(3_000));
        tray.paste(1, Bytes(10));
        tray.reference("src/lib/design/tokens.css");
        let items = tray.items();
        assert_eq!((items[0].tag().as_deref(), items[0].meta().as_str()), (Some("¶"), "84 lines"));
        assert_eq!(items[1].meta(), "1 line");
        assert_eq!(items[2].tag().as_deref(), Some("@"));
        let shot = Attachment { id: AttachmentId(9), name: Arc::from("settings-dark.png"), content: Content::Image, size: Some(Bytes(1_200_000)), delivery: Delivery::Read, state: State::Ready };
        assert_eq!(shot.caption(), "settings-dark.png · 1.2 MB");
        assert_eq!(shot.tag(), None);
    }

    #[test]
    fn images_narrow_auto() {
        let mut tray = Tray::default();
        assert_eq!(tray.routing_note(&["Claude"]), None);
        let id = tray.begin("settings-dark.png");
        assert_eq!(tray.routing_note(&["Claude", "Codex", "Antigravity"]).as_deref(), Some("Images narrow Auto to Claude, Codex, Antigravity"));
        tray.probed(id, Err(ReadError::Missing));
        assert_eq!(tray.routing_note(&["Claude"]), None, "a refused image narrows nothing");
    }

    #[test]
    fn the_drop_target_counts() {
        assert_eq!(Incoming { files: 3, size: Some(Bytes(4_100_000)) }.headline(), "3 files · 4.1 MB");
        assert_eq!(Incoming { files: 1, size: None }.headline(), "1 file");
    }

    #[test]
    fn tags_fall_back_sensibly() {
        let mk = |name: &str, content| Attachment { id: AttachmentId(0), name: Arc::from(name), content, size: None, delivery: Delivery::Read, state: State::Ready };
        assert_eq!(mk("Makefile", Content::Text).tag().as_deref(), Some("TXT"));
        assert_eq!(mk("blob", Content::Other).tag().as_deref(), Some("FILE"));
        assert_eq!(mk("archive.tar.gz", Content::Other).tag().as_deref(), Some("GZ"));
        assert_eq!(mk("x.longext", Content::Other).tag().as_deref(), Some("FILE"));
        assert_eq!(mk(".env", Content::Text).tag().as_deref(), Some("TXT"));
        assert_eq!(mk("build", Content::Folder).tag().as_deref(), Some("DIR"));
        assert_eq!(mk("clip.mov", Content::Video).fallback_tag(), "MOV");
        assert_eq!(mk("shot.png", Content::Image).fallback_tag(), "PNG");
        assert_eq!(mk("blob", Content::Video).fallback_tag(), "VID");
    }

    #[test]
    fn remove_admitting_reports_newly_reading_files() {
        let mut tray = Tray::new(Limits { max_count: 1, ..Limits::DEFAULT });
        let a = tray.begin("a.txt");
        let b = tray.begin("b.txt");
        let c = tray.paste(2, Bytes(20));
        assert!(tray.is_full());
        let (removed, admitted) = tray.remove_admitting(a);
        assert!(removed);
        assert_eq!(admitted, vec![b]);
        assert_eq!(tray.items()[0].state, State::Reading);
        assert!(tray.items().iter().any(|x| x.id == c && x.refused()));
    }

    #[test]
    fn long_paste_and_file_uri_lists_are_recognised() {
        assert!(!is_long_paste("hello world"));
        assert!(!is_long_paste("   \n\n\n"));
        assert!(is_long_paste(&"a\n".repeat(LONG_PASTE_LINES)));
        assert!(is_long_paste(&"x".repeat(LONG_PASTE_BYTES)));

        assert_eq!(
            parse_file_uri_list("# comment\nfile:///tmp/my%20shot.png\r\nfile://localhost/tmp/a.txt\n"),
            Some(vec!["/tmp/my shot.png".to_owned(), "/tmp/a.txt".to_owned()])
        );
        assert_eq!(parse_file_uri_list("file:///C:/Users/me/a.png"), Some(vec!["C:/Users/me/a.png".to_owned()]));
        assert_eq!(parse_file_uri_list("https://example.com/a.png"), None);
        assert_eq!(parse_file_uri_list("file:///tmp/a.png\nplain text"), None);
        assert_eq!(parse_file_uri_list("file:///tmp/bad%2"), None);
    }
}
