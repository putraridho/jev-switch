//! The session list: grouping by day, search over titles with ranking, the open session; and
//! the working-folder picker's state. Pure: today's day and every listing come in as
//! arguments, so all of it is tested without a clock, a disk or a window.
//!
//! The list is an aggregate: [`SessionList`] is its root, and only it decides which session is
//! open. Views read it through [`SessionList::view`], which returns indices into the list
//! (no copies of titles), so a frame never clones the sessions.

use std::borrow::Cow;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A day, counted in whole local days from any fixed origin (the adapter picks one, such as
/// the Unix epoch in the user's time zone). Only differences between days matter here.
pub type Day = i64;

/// A session's identity: it lasts across renames, pins and moves between groups.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, PartialOrd, Ord)]
pub struct SessionId(pub u64);

/// One chat session as the list shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    /// Its identity.
    pub id: SessionId,
    /// The title the agent or the user gave it; `None` until the first reply names it.
    pub title: Option<Arc<str>>,
    /// The user's first message, for an untitled session's row.
    pub first_message: Arc<str>,
    /// The providers that answered, in order of first answer; empty when none has yet.
    pub providers: Vec<Arc<str>>,
    /// The working folder's last part ("jev-switch").
    pub folder: Arc<str>,
    /// The day of its last turn.
    pub last_active: Day,
    /// Pinned to the top of the list.
    pub pinned: bool,
    /// Archived: out of the list, counted under "Archived".
    pub archived: bool,
    /// Started in jev-code (the terminal) rather than here.
    pub from_terminal: bool,
    /// Its tags, one lowercase word each, sorted.
    pub tags: Vec<Arc<str>>,
}

/// How many characters of an untitled session's first message its row quotes.
const QUOTE_CHARS: usize = 26;

/// The words for a session that no provider has answered yet.
pub const NO_REPLY: &str = "No reply";

impl Session {
    /// The row's title: the given title, else "Untitled · “<the first message>…”".
    pub fn display_title(&self) -> Cow<'_, str> {
        match &self.title {
            Some(title) => Cow::Borrowed(title),
            None => {
                let first = self.first_message.trim();
                let mut quote: String = first.chars().take(QUOTE_CHARS).collect();
                if first.chars().nth(QUOTE_CHARS).is_some() {
                    quote = quote.trim_end().to_owned();
                    quote.push('…');
                }
                Cow::Owned(format!("Untitled · “{quote}”"))
            }
        }
    }

    /// Who answered: "Claude", "Claude, Codex", or [`NO_REPLY`].
    pub fn who(&self) -> Cow<'_, str> {
        match self.providers.as_slice() {
            [] => Cow::Borrowed(NO_REPLY),
            [one] => Cow::Borrowed(one),
            many => Cow::Owned(many.iter().map(|p| &**p).collect::<Vec<_>>().join(", ")),
        }
    }

    /// The meta line after the folder: " · from jev-code" for a terminal session, then each
    /// tag as " · #tag".
    pub fn origin(&self) -> String {
        let mut line = String::new();
        if self.from_terminal {
            line.push_str(" · from jev-code");
        }
        for tag in &self.tags {
            line.push_str(" · #");
            line.push_str(tag);
        }
        line
    }

    /// The line a search over places (the command palette) shows after the title: when and
    /// where ("Yesterday · jev-switch").
    pub fn place_meta(&self, today: Day) -> String {
        format!("{} · {}", Group::of(self.last_active, today).label(), self.folder)
    }

    /// Whether no provider has answered yet (the row's title is muted).
    pub fn unanswered(&self) -> bool {
        self.providers.is_empty()
    }
}

/// A group of rows in the list, in the order the list shows them.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, PartialOrd, Ord)]
pub enum Group {
    /// Pinned sessions, whatever their day.
    Pinned,
    /// Last active today (or, with a skewed clock, later).
    Today,
    /// Last active yesterday.
    Yesterday,
    /// Two to seven days ago.
    Previous7Days,
    /// Eight to thirty days ago.
    Previous30Days,
    /// Longer ago: folded behind "Older sessions".
    Older,
}

impl Group {
    /// The group a session last active on `day` falls in, seen on `today`.
    pub fn of(day: Day, today: Day) -> Self {
        match today - day {
            i64::MIN..=0 => Self::Today,
            1 => Self::Yesterday,
            2..=7 => Self::Previous7Days,
            8..=30 => Self::Previous30Days,
            _ => Self::Older,
        }
    }

    /// The heading over the group.
    pub fn label(self) -> &'static str {
        match self {
            Self::Pinned => "Pinned",
            Self::Today => "Today",
            Self::Yesterday => "Yesterday",
            Self::Previous7Days => "Previous 7 days",
            Self::Previous30Days => "Previous 30 days",
            Self::Older => "Older",
        }
    }
}

/// Where a query matched, best first; a lower rank sorts earlier.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, PartialOrd, Ord)]
pub enum Rank {
    /// The title starts with the query.
    Prefix,
    /// The query starts a word of the title.
    WordStart,
    /// The query is inside a word of the title.
    Inside,
    /// Every word of the query is in the title, apart.
    Words,
    /// Only the folder matched.
    Folder,
}

/// A session that matched a query: where, and what to mark in its title.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Hit {
    /// How well it matched.
    pub rank: Rank,
    /// Byte ranges of the display title to mark, in order, not overlapping.
    pub marks: Vec<Range<usize>>,
}

/// Finds `needle` in `hay` ignoring case; the byte range in `hay`. `needle` is already
/// lowercase. ASCII text takes a fast path; other text compares char by char, so the range
/// always lands on `hay`'s own char boundaries.
pub fn find_ignoring_case(hay: &str, needle: &str) -> Option<Range<usize>> {
    find_from(hay, needle, 0)
}

fn find_from(hay: &str, needle: &str, from: usize) -> Option<Range<usize>> {
    if needle.is_empty() {
        return None;
    }
    if hay.is_ascii() && needle.is_ascii() {
        let (h, n) = (hay.as_bytes(), needle.as_bytes());
        if n.len() > h.len() {
            return None;
        }
        return (from..=h.len() - n.len()).find(|&i| h[i..i + n.len()].eq_ignore_ascii_case(n)).map(|i| i..i + n.len());
    }
    hay.char_indices().filter(|(i, _)| *i >= from).find_map(|(start, _)| {
        let mut rest = hay[start..].char_indices();
        let mut end = start;
        let mut want = needle.chars();
        let mut pending = want.next();
        while let Some(w) = pending {
            let (offset, c) = rest.next()?;
            let mut lower = c.to_lowercase();
            if lower.next() != Some(w) {
                return None;
            }
            pending = want.next();
            // A char whose lowercase is several chars (İ → i̇) must match them all.
            for extra in lower {
                if pending != Some(extra) {
                    return None;
                }
                pending = want.next();
            }
            end = start + offset + c.len_utf8();
        }
        Some(start..end)
    })
}

fn word_start(text: &str, at: usize) -> bool {
    text[..at].chars().next_back().is_none_or(|c| !c.is_alphanumeric())
}

/// A query, trimmed and lowercased once, matched against many titles.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Query {
    phrase: String,
    words: Vec<String>,
}

impl Query {
    /// Reads what was typed.
    pub fn new(typed: &str) -> Self {
        let phrase = typed.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
        let words = phrase.split(' ').filter(|w| !w.is_empty()).map(str::to_owned).collect();
        Self { phrase, words }
    }

    /// Nothing typed (blank counts as nothing).
    pub fn is_empty(&self) -> bool {
        self.phrase.is_empty()
    }

    /// How `title` (in folder `folder`) matches, if it does.
    pub fn rank(&self, title: &str, folder: &str) -> Option<Hit> {
        if self.is_empty() {
            return None;
        }
        // The best place for the whole phrase: the start, then a word's start, then anywhere.
        let mut best: Option<(Rank, Range<usize>)> = None;
        let mut from = 0;
        while let Some(found) = find_from(title, &self.phrase, from) {
            let rank = if found.start == 0 {
                Rank::Prefix
            } else if word_start(title, found.start) {
                Rank::WordStart
            } else {
                Rank::Inside
            };
            if best.as_ref().is_none_or(|(r, _)| rank < *r) {
                best = Some((rank, found.clone()));
            }
            if rank != Rank::Inside {
                break;
            }
            from = found.start + title[found.start..].chars().next().map_or(1, char::len_utf8);
        }
        if let Some((rank, range)) = best {
            return Some(Hit { rank, marks: vec![range] });
        }
        if self.words.len() > 1 {
            let mut marks: Vec<Range<usize>> = Vec::with_capacity(self.words.len());
            for word in &self.words {
                marks.push(find_ignoring_case(title, word)?);
            }
            marks.sort_by_key(|r| r.start);
            marks.dedup_by(|b, a| {
                // Merge overlapping marks ("dark" and "dar"): one highlight.
                if b.start <= a.end {
                    a.end = a.end.max(b.end);
                    true
                } else {
                    false
                }
            });
            return Some(Hit { rank: Rank::Words, marks });
        }
        find_ignoring_case(folder, &self.phrase).map(|_| Hit { rank: Rank::Folder, marks: Vec::new() })
    }
}

/// A row of the list as the view draws it: which session, and what to mark in its title.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Row {
    /// The session's index in [`SessionList::sessions`].
    pub index: usize,
    /// Byte ranges of its display title to mark (empty unless searching).
    pub marks: Vec<Range<usize>>,
}

/// The list as shown: the groups with their rows, and what is folded away.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ListView {
    /// Each group that has rows, in order.
    pub groups: Vec<(Group, Vec<Row>)>,
    /// Sessions older than thirty days, folded behind "Older sessions" (0 while searching:
    /// a search looks through them too).
    pub older: usize,
    /// Archived sessions, behind "Archived".
    pub archived: usize,
    /// Whether this is a search's result.
    pub searching: bool,
    /// Whether these are the archived sessions (with "Back to sessions" under them).
    pub viewing_archived: bool,
}

impl ListView {
    /// How many rows it shows.
    pub fn len(&self) -> usize {
        self.groups.iter().map(|(_, rows)| rows.len()).sum()
    }

    /// Whether it shows no rows.
    pub fn is_empty(&self) -> bool {
        self.groups.iter().all(|(_, rows)| rows.is_empty())
    }

    /// The count over a search's result ("3 sessions"); `None` when not searching.
    pub fn count_line(&self) -> Option<String> {
        self.searching.then(|| sessions_count(self.len()))
    }

    /// "Older sessions · 188 more" while some are folded.
    pub fn older_line(&self) -> Option<String> {
        (self.older > 0).then(|| format!("Older sessions · {} more", self.older))
    }

    /// "Archived · 14" while any are archived; "‹ Back to sessions" while they are shown.
    pub fn archived_line(&self) -> Option<String> {
        if self.viewing_archived {
            return Some(BACK_TO_SESSIONS.to_owned());
        }
        (self.archived > 0 && !self.searching).then(|| format!("Archived · {}", self.archived))
    }
}

/// How many of `sessions` work in the folder named `folder` (a worktree's folder name is its
/// branch, so the sessions sharing a worktree are the ones with its name).
pub fn working_in(sessions: &[Session], folder: &str) -> usize {
    sessions.iter().filter(|session| &*session.folder == folder).count()
}

/// "1 session", "3 sessions".
pub fn sessions_count(n: usize) -> String {
    if n == 1 {
        "1 session".to_owned()
    } else {
        format!("{n} sessions")
    }
}

/// The search field's placeholder.
pub const SEARCH_PLACEHOLDER: &str = "Search sessions";
/// The link under the archived sessions.
pub const BACK_TO_SESSIONS: &str = "‹ Back to sessions";
/// What a search with no hits says.
pub const NO_MATCH: &str = "No sessions match.";
/// The link under it.
pub const CLEAR_SEARCH: &str = "Clear search";

/// What a row's menu offers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RowAction {
    /// Pin it to the top, or unpin it.
    Pin,
    /// Give it a title.
    Rename,
    /// Tag it.
    Tag,
    /// Save the transcript as Markdown.
    Export,
    /// Move it out of the list.
    Archive,
    /// Bring it back from the archive.
    Unarchive,
}

impl RowAction {
    /// Every action, in the menu's order.
    pub const ALL: [Self; 5] = [Self::Pin, Self::Rename, Self::Tag, Self::Export, Self::Archive];

    /// The menu of a row: the archived ones can only come back or be exported.
    pub fn menu(archived: bool) -> &'static [Self] {
        if archived {
            &[Self::Unarchive, Self::Export]
        } else {
            &Self::ALL
        }
    }

    /// Its label; `pinned` turns Pin into Unpin.
    pub fn label(self, pinned: bool) -> &'static str {
        match self {
            Self::Pin if pinned => "Unpin",
            Self::Pin => "Pin",
            Self::Rename => "Rename…",
            Self::Tag => "Tag…",
            Self::Export => "Export as Markdown",
            Self::Archive => "Archive",
            Self::Unarchive => "Unarchive",
        }
    }

}

/// The longest tag.
pub const TAG_MAX: usize = 32;

/// Why typed text is not a tag.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TagError {
    /// Nothing typed.
    Empty,
    /// More than one word, or a character other than letters, digits, `-`, `_` and `.`.
    NotAWord,
    /// Over [`TAG_MAX`] characters.
    TooLong,
}

impl TagError {
    /// What the prompt says.
    pub fn message(self) -> &'static str {
        match self {
            Self::Empty => "Type a tag.",
            Self::NotAWord => "A tag is one word: letters, digits, - _ .",
            Self::TooLong => "A tag is at most 32 characters.",
        }
    }
}

/// The tag typed: one lowercase word of letters, digits, `-`, `_` and `.`, at most 32
/// characters; a leading `#` is dropped. The same rule the sessions store keeps, so the
/// prompt can say so before sending.
pub fn parse_tag(typed: &str) -> Result<String, TagError> {
    let word = typed.trim().trim_start_matches('#');
    if word.is_empty() {
        return Err(TagError::Empty);
    }
    if !word.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.')) {
        return Err(TagError::NotAWord);
    }
    if word.chars().count() > TAG_MAX {
        return Err(TagError::TooLong);
    }
    Ok(word.to_lowercase())
}

/// What an open session is doing, as its row in the list marks it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Activity {
    /// Its turn runs.
    Working,
    /// It waits on the person: an approval or a question.
    Waiting,
    /// Its turn finished while it was out of sight; the answer is not read yet.
    Finished,
}

impl Activity {
    /// What its mark says to a screen reader and on hover.
    pub fn words(self) -> &'static str {
        match self {
            Self::Working => "Working",
            Self::Waiting => "Waiting for you",
            Self::Finished => "Finished, not read yet",
        }
    }
}

/// `fresh` in the order of `shown` (the list as it stands under the pointer), so a row does
/// not move away from a click: a shown session keeps its place and its day (its group), and
/// sessions not shown yet come first, as they came.
pub fn hold_order(shown: &[Session], mut fresh: Vec<Session>) -> Vec<Session> {
    let place = |id: SessionId| shown.iter().position(|s| s.id == id).map_or(0, |at| at + 1);
    for session in &mut fresh {
        if let Some(was) = shown.iter().find(|s| s.id == session.id) {
            session.last_active = was.last_active;
        }
    }
    // Stable: new ones (place 0) keep their own order.
    fresh.sort_by_key(|session| place(session.id));
    fresh
}

/// The sessions, newest first, and the one open: the aggregate root.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SessionList {
    sessions: Vec<Session>,
    open: Option<SessionId>,
    show_older: bool,
    /// The list shows the archived sessions instead of the rest.
    show_archived: bool,
}

impl SessionList {
    /// The list of `sessions` (any order; it keeps them newest first, pinned order aside).
    pub fn new(mut sessions: Vec<Session>) -> Self {
        sessions.sort_by_key(|s| std::cmp::Reverse(s.last_active));
        Self { sessions, open: None, show_older: false, show_archived: false }
    }

    /// Every session, newest first.
    pub fn sessions(&self) -> &[Session] {
        &self.sessions
    }

    /// The open session.
    pub fn open_id(&self) -> Option<SessionId> {
        self.open
    }

    /// The open session's record.
    pub fn open_session(&self) -> Option<&Session> {
        self.open.and_then(|id| self.get(id))
    }

    /// The session `id`.
    pub fn get(&self, id: SessionId) -> Option<&Session> {
        self.sessions.iter().find(|s| s.id == id)
    }

    /// Opens `id`; false (and nothing changes) when there is no such session or it is
    /// archived.
    pub fn open(&mut self, id: SessionId) -> bool {
        match self.get(id) {
            Some(session) if !session.archived => {
                self.open = Some(id);
                true
            }
            _ => false,
        }
    }

    /// A new session: none open until its first turn makes one.
    pub fn start_new(&mut self) {
        self.open = None;
    }

    /// Unfolds "Older sessions".
    pub fn show_older(&mut self) {
        self.show_older = true;
    }

    /// Adds or replaces a session (a new turn, a rename), keeping newest first.
    pub fn upsert(&mut self, session: Session) {
        self.sessions.retain(|s| s.id != session.id);
        let at = self.sessions.partition_point(|s| s.last_active > session.last_active);
        self.sessions.insert(at, session);
    }

    /// Pins or unpins `id`; false when there is no such session.
    pub fn toggle_pin(&mut self, id: SessionId) -> bool {
        self.sessions.iter_mut().find(|s| s.id == id).map(|s| s.pinned = !s.pinned).is_some()
    }

    /// Shows the archived sessions in place of the rest (`true`), or the rest again.
    pub fn set_show_archived(&mut self, show: bool) {
        self.show_archived = show;
    }

    /// Whether the list shows the archived sessions.
    pub fn archived_shown(&self) -> bool {
        self.show_archived
    }

    /// Brings `id` back out of the archive; false when there is no such session.
    pub fn unarchive(&mut self, id: SessionId) -> bool {
        let Some(session) = self.sessions.iter_mut().find(|s| s.id == id) else { return false };
        session.archived = false;
        true
    }

    /// Adds `tag` to `id` (kept sorted, once); false when there is no such session.
    pub fn tag(&mut self, id: SessionId, tag: &str) -> bool {
        let Some(session) = self.sessions.iter_mut().find(|s| s.id == id) else { return false };
        if !session.tags.iter().any(|t| &**t == tag) {
            session.tags.push(Arc::from(tag));
            session.tags.sort();
        }
        true
    }

    /// Archives `id`; the open session closes when it is the one archived.
    pub fn archive(&mut self, id: SessionId) -> bool {
        let Some(session) = self.sessions.iter_mut().find(|s| s.id == id) else { return false };
        session.archived = true;
        if self.open == Some(id) {
            self.open = None;
        }
        true
    }

    /// The list as seen on `today`, filtered by `query` when it isn't empty: groups in order,
    /// a search's rows best first inside each group (then newest), the rest newest first.
    pub fn view(&self, query: &Query, today: Day) -> ListView {
        let searching = !query.is_empty();
        let mut groups: Vec<(Group, Vec<(Rank, Row)>)> = Vec::new();
        let (mut older, mut archived) = (0, 0);
        for (index, session) in self.sessions.iter().enumerate() {
            if session.archived {
                archived += 1;
            }
            if session.archived != self.show_archived {
                continue;
            }
            let group = if session.pinned { Group::Pinned } else { Group::of(session.last_active, today) };
            let (rank, marks) = if searching {
                match query.rank(&session.display_title(), &session.folder) {
                    Some(hit) => (hit.rank, hit.marks),
                    None => continue,
                }
            } else {
                if group == Group::Older && !self.show_older && !self.show_archived {
                    older += 1;
                    continue;
                }
                (Rank::Prefix, Vec::new())
            };
            let row = Row { index, marks };
            match groups.iter_mut().find(|(g, _)| *g == group) {
                Some((_, rows)) => rows.push((rank, row)),
                None => groups.push((group, vec![(rank, row)])),
            }
        }
        groups.sort_by_key(|(g, _)| *g);
        let groups = groups
            .into_iter()
            .map(|(group, mut rows)| {
                // Stable: equal ranks stay newest first.
                rows.sort_by_key(|(rank, _)| *rank);
                (group, rows.into_iter().map(|(_, row)| row).collect())
            })
            .collect();
        ListView { groups, older, archived, searching, viewing_archived: self.show_archived }
    }
}

/// The drawer's width in a window `width` wide: the window less 48 px, at most 360, at
/// compact; 320 at medium.
pub fn drawer_width(width: f32, compact: bool) -> f32 {
    if compact {
        (width - 48.0).min(360.0)
    } else {
        320.0
    }
}

// ---------- the working-folder picker ----------

/// Why a folder couldn't be listed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FolderError {
    /// No folder there.
    NotFound,
    /// There, but it can't be read.
    Unreadable,
}

impl FolderError {
    /// The line under the path.
    pub fn message(self) -> &'static str {
        "Folder not found or unreadable."
    }
}

/// Lists the folders inside a folder. Implementations touch the disk, so callers run
/// [`FolderLister::list`] off the UI thread; it returns names only (no trailing slash, any
/// order), and never fails halfway: on error nothing is returned.
pub trait FolderLister: Send + Sync {
    /// The names of the folders directly inside `path`.
    fn list(&self, path: &Path) -> Result<Vec<String>, FolderError>;
}

/// A request for a listing; an answer for an older ticket is dropped.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Ticket(u64);

/// The words under the folder list.
pub const FOLDER_NOTE: &str = "Agents can only touch files inside this folder.";
/// The row that goes to the parent.
pub const UP_ONE: &str = "↑  Up one folder";
/// The picker's title.
pub const FOLDER_TITLE: &str = "Working folder";
/// What the list says when the folder has no folders inside.
pub const NO_FOLDERS: &str = "No folders inside.";
/// The button that takes the folder.
pub const USE_FOLDER: &str = "Use folder";

/// What choosing a folder does to the open conversation, which the picker says before it does it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum FolderEffect {
    /// Nothing has been said yet: the session simply works in the folder.
    #[default]
    Switch,
    /// The conversation so far is left behind and a new one starts in the folder.
    StartsNew,
    /// The session's own folder is gone: the conversation carries on in the folder.
    CarriesOn,
}

impl FolderEffect {
    /// The picker's button.
    pub fn button(self) -> &'static str {
        match self {
            Self::Switch => USE_FOLDER,
            Self::StartsNew => "Start new chat here",
            Self::CarriesOn => "Carry on here",
        }
    }

    /// The words under the folder list.
    pub fn note(self) -> &'static str {
        match self {
            Self::Switch => FOLDER_NOTE,
            Self::StartsNew => "This starts a new conversation. Agents can only touch files inside this folder.",
            Self::CarriesOn => "The conversation carries on in this folder, which agents can touch.",
        }
    }
}

/// The working-folder picker: the folder asked for (typed, or reached through a row), the
/// last folder that listed and its folders, and which request is current. A folder that
/// fails to list leaves the last good listing in place under the error, so the person can
/// still pick from it.
#[derive(Clone, Debug, PartialEq)]
pub struct FolderPicker {
    path: PathBuf,
    shown: PathBuf,
    folders: Vec<Arc<str>>,
    loading: bool,
    error: Option<FolderError>,
    asked: u64,
}

impl FolderPicker {
    /// The picker open on `path`, waiting for its first listing.
    pub fn new(path: PathBuf) -> (Self, Ticket) {
        let picker = Self { shown: path.clone(), path, folders: Vec::new(), loading: true, error: None, asked: 1 };
        (picker, Ticket(1))
    }

    /// The folder asked for.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The folder whose folders are listed.
    pub fn shown(&self) -> &Path {
        &self.shown
    }

    /// The folders inside [`Self::shown`], sorted, hidden ones left out.
    pub fn folders(&self) -> &[Arc<str>] {
        &self.folders
    }

    /// Whether a listing is on its way.
    pub fn loading(&self) -> bool {
        self.loading
    }

    /// Why the folder asked for didn't list.
    pub fn error(&self) -> Option<FolderError> {
        self.error
    }

    /// Goes to `path` (typed, or a row clicked); the ticket to list it with.
    pub fn go(&mut self, path: PathBuf) -> Ticket {
        self.path = path;
        self.loading = true;
        self.error = None;
        self.asked += 1;
        Ticket(self.asked)
    }

    /// Into the folder `name` inside the one listed.
    pub fn enter(&mut self, name: &str) -> Ticket {
        let next = self.shown.join(name);
        self.go(next)
    }

    /// Up to the listed folder's parent; `None` (nothing changes) at the root.
    pub fn up(&mut self) -> Option<Ticket> {
        let parent = self.shown.parent()?.to_path_buf();
        Some(self.go(parent))
    }

    /// Whether there is a parent to go up to.
    pub fn can_go_up(&self) -> bool {
        self.shown.parent().is_some()
    }

    /// A listing came back; false (dropped) when it answers an older request.
    pub fn listed(&mut self, ticket: Ticket, result: Result<Vec<String>, FolderError>) -> bool {
        if ticket.0 != self.asked {
            return false;
        }
        self.loading = false;
        match result {
            Ok(names) => {
                self.shown = self.path.clone();
                self.folders = sorted_folders(names);
            }
            Err(error) => self.error = Some(error),
        }
        true
    }

    /// The folder asked for can be used: it listed.
    pub fn usable(&self) -> bool {
        !self.loading && self.error.is_none() && self.path == self.shown
    }
}

/// Hidden folders left out, the rest sorted the way a person reads them (case aside).
pub fn sorted_folders(names: Vec<String>) -> Vec<Arc<str>> {
    let mut names: Vec<String> = names.into_iter().filter(|n| !n.starts_with('.') && !n.is_empty()).collect();
    names.sort_by_cached_key(|n| (n.to_lowercase(), n.clone()));
    names.into_iter().map(Arc::from).collect()
}

/// `path` with the home folder as `~` ("~/src/jev-switch").
pub fn tilde(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

/// What was typed as a path: `~` and `~/…` under the home folder, the rest as written,
/// surrounding blanks dropped.
pub fn expand_tilde(typed: &str, home: Option<&Path>) -> PathBuf {
    let typed = typed.trim();
    match (typed.strip_prefix('~'), home) {
        (Some(""), Some(home)) => home.to_path_buf(),
        (Some(rest), Some(home)) if rest.starts_with('/') => home.join(rest.trim_start_matches('/')),
        _ => PathBuf::from(typed),
    }
}

/// `path` shortened from the left to at most `max` characters, whole folder names kept:
/// "…/src/jev-switch/dashboard". The last name stays even when it alone is longer.
pub fn elide_left(path: &str, max: usize) -> Cow<'_, str> {
    if path.chars().count() <= max {
        return Cow::Borrowed(path);
    }
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let mut kept = 0;
    let mut len = 1; // the "…"
    for part in parts.iter().rev() {
        let add = part.chars().count() + 1;
        if kept > 0 && len + add > max {
            break;
        }
        len += add;
        kept += 1;
    }
    Cow::Owned(format!("…/{}", parts[parts.len() - kept.max(1)..].join("/")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(id: u64, title: &str, day: Day) -> Session {
        Session {
            id: SessionId(id),
            title: Some(title.into()),
            first_message: "".into(),
            providers: vec!["Claude".into()],
            folder: "jev-switch".into(),
            last_active: day,
            pinned: false,
            archived: false,
            from_terminal: false,
            tags: Vec::new(),
        }
    }

    const TODAY: Day = 20_000;

    #[test]
    fn the_sessions_in_a_worktree_are_the_ones_with_its_folder_name() {
        let mut other = session(2, "b", TODAY);
        other.folder = "feat-x".into();
        let mut third = session(3, "c", TODAY);
        third.folder = "feat-x".into();
        let list = [session(1, "a", TODAY), other, third];
        assert_eq!(working_in(&list, "feat-x"), 2);
        assert_eq!(working_in(&list, "feat-y"), 0);
    }

    fn titles(list: &SessionList, view: &ListView) -> Vec<(Group, Vec<String>)> {
        view.groups
            .iter()
            .map(|(g, rows)| (*g, rows.iter().map(|r| list.sessions()[r.index].display_title().into_owned()).collect()))
            .collect()
    }

    #[test]
    fn groups_by_day_newest_first() {
        assert_eq!(Group::of(TODAY, TODAY), Group::Today);
        assert_eq!(Group::of(TODAY + 2, TODAY), Group::Today, "a skewed clock is today");
        assert_eq!(Group::of(TODAY - 1, TODAY), Group::Yesterday);
        assert_eq!(Group::of(TODAY - 2, TODAY), Group::Previous7Days);
        assert_eq!(Group::of(TODAY - 7, TODAY), Group::Previous7Days);
        assert_eq!(Group::of(TODAY - 8, TODAY), Group::Previous30Days);
        assert_eq!(Group::of(TODAY - 30, TODAY), Group::Previous30Days);
        assert_eq!(Group::of(TODAY - 31, TODAY), Group::Older);

        let mut pinned = session(5, "Release checklist", TODAY - 40);
        pinned.pinned = true;
        let list = SessionList::new(vec![
            session(1, "B yesterday", TODAY - 1),
            session(2, "A today", TODAY),
            session(3, "C week", TODAY - 3),
            session(4, "D old", TODAY - 60),
            pinned,
        ]);
        let view = list.view(&Query::default(), TODAY);
        assert_eq!(
            titles(&list, &view),
            vec![
                (Group::Pinned, vec!["Release checklist".to_owned()]),
                (Group::Today, vec!["A today".to_owned()]),
                (Group::Yesterday, vec!["B yesterday".to_owned()]),
                (Group::Previous7Days, vec!["C week".to_owned()]),
            ]
        );
        assert_eq!(view.older, 1);
        assert_eq!(view.older_line().as_deref(), Some("Older sessions · 1 more"));
        assert_eq!(view.count_line(), None);
    }

    #[test]
    fn older_unfold_and_archived_count() {
        let mut gone = session(3, "Gone", TODAY);
        gone.archived = true;
        let mut list = SessionList::new(vec![session(1, "Old", TODAY - 90), session(2, "New", TODAY), gone]);
        let view = list.view(&Query::default(), TODAY);
        assert_eq!(view.len(), 1);
        assert_eq!(view.archived_line().as_deref(), Some("Archived · 1"));
        list.show_older();
        let view = list.view(&Query::default(), TODAY);
        assert_eq!(view.groups.last().map(|(g, _)| *g), Some(Group::Older));
        assert_eq!(view.older, 0);
        assert_eq!(view.older_line(), None);
    }

    #[test]
    #[allow(clippy::single_range_in_vec_init)]
    fn ranks_prefix_then_word_start_then_inside_then_words() {
        let q = Query::new("  Dark   MODE ");
        assert_eq!(q.rank("Dark mode toggle", "x").map(|h| h.rank), Some(Rank::Prefix));
        assert_eq!(q.rank("Add a dark mode toggle", "x").map(|h| (h.rank, h.marks)), Some((Rank::WordStart, [6..15].to_vec())));
        assert_eq!(q.rank("Undark mode", "x").map(|h| h.rank), Some(Rank::Inside));
        assert_eq!(q.rank("Mode for the dark", "x").map(|h| (h.rank, h.marks)), Some((Rank::Words, vec![0..4, 13..17])));
        assert_eq!(q.rank("Light theme", "dark-mode").map(|h| h.rank), None);
        assert_eq!(Query::new("jev").rank("Light theme", "jev-switch").map(|h| (h.rank, h.marks)), Some((Rank::Folder, vec![])));
        assert_eq!(Query::new("   ").rank("anything", "x"), None);
        // A word-start match later in the title beats an inside match earlier.
        assert_eq!(Query::new("art").rank("Start the art", "x").map(|h| (h.rank, h.marks)), Some((Rank::WordStart, [10..13].to_vec())));
    }

    #[test]
    fn search_keeps_groups_and_orders_by_rank_in_each() {
        let list = SessionList::new(vec![
            session(1, "Add a dark mode toggle to the settings page", TODAY),
            session(2, "Fix contrast of the dark mode waffle", TODAY),
            session(3, "Dark mode first", TODAY - 1 + 1),
            session(4, "Theme tokens: dark mode palette review", TODAY - 5),
            session(5, "Router weights", TODAY),
        ]);
        let view = list.view(&Query::new("dark mode"), TODAY);
        assert!(view.searching);
        assert_eq!(view.count_line().as_deref(), Some("4 sessions"));
        let shown = titles(&list, &view);
        assert_eq!(shown[0].0, Group::Today);
        assert_eq!(shown[0].1[0], "Dark mode first");
        assert_eq!(shown[1], (Group::Previous7Days, vec!["Theme tokens: dark mode palette review".to_owned()]));
        assert!(list.view(&Query::new("nothing like it"), TODAY).is_empty());
    }

    #[test]
    fn search_looks_through_older_sessions() {
        let list = SessionList::new(vec![session(1, "Port the gateway", TODAY - 200)]);
        let view = list.view(&Query::new("gateway"), TODAY);
        assert_eq!(view.len(), 1);
        assert_eq!(view.older, 0);
    }

    #[test]
    fn case_folding_lands_on_char_boundaries() {
        assert_eq!(find_ignoring_case("Ärger mit ÄRGER", "ärger"), Some(0..6));
        assert_eq!(find_ignoring_case("über ÜBER", "über").map(|r| r.start), Some(0));
        assert_eq!(find_from("über ÜBER", "über", 1), Some(6..11));
        assert_eq!(find_ignoring_case("زر الوضع الداكن", "الداكن"), Some(16..28));
        assert_eq!(find_ignoring_case("abc", ""), None);
        assert_eq!(find_ignoring_case("ab", "abc"), None);
    }

    #[test]
    fn untitled_rows_quote_the_first_message() {
        let mut s = session(1, "", TODAY);
        s.title = None;
        s.first_message = "can you look at the flaky watch test again".into();
        s.providers.clear();
        assert_eq!(s.display_title(), "Untitled · “can you look at the flaky…”");
        assert_eq!(s.who(), NO_REPLY);
        assert!(s.unanswered());
        s.first_message = "short".into();
        assert_eq!(s.display_title(), "Untitled · “short”");
        s.providers = vec!["Claude".into(), "Codex".into()];
        assert_eq!(s.who(), "Claude, Codex");
        s.from_terminal = true;
        assert_eq!(s.origin(), " · from jev-code");
        s.tags = vec!["release".into(), "ui".into()];
        assert_eq!(s.origin(), " · from jev-code · #release · #ui");
    }

    #[test]
    fn a_tag_is_one_lowercase_word() {
        assert_eq!(parse_tag("  #Release "), Ok("release".to_owned()));
        assert_eq!(parse_tag("v1.4_rc-2"), Ok("v1.4_rc-2".to_owned()));
        assert_eq!(parse_tag(" # "), Err(TagError::Empty));
        assert_eq!(parse_tag("two words"), Err(TagError::NotAWord));
        assert_eq!(parse_tag("a/b"), Err(TagError::NotAWord));
        assert_eq!(parse_tag(&"x".repeat(33)), Err(TagError::TooLong));
        assert!(parse_tag(&"x".repeat(32)).is_ok());
        assert_eq!(TagError::NotAWord.message(), "A tag is one word: letters, digits, - _ .");
    }

    #[test]
    fn tagging_keeps_each_tag_once_and_sorted() {
        let mut list = SessionList::new(vec![session(1, "A", TODAY)]);
        assert!(list.tag(SessionId(1), "ui"));
        assert!(list.tag(SessionId(1), "bug"));
        assert!(list.tag(SessionId(1), "ui"));
        assert_eq!(list.get(SessionId(1)).map(|s| s.tags.iter().map(|t| &**t).collect::<Vec<_>>()), Some(vec!["bug", "ui"]));
        assert!(!list.tag(SessionId(9), "x"));
    }

    #[test]
    fn only_a_listed_session_opens_and_archiving_closes_it() {
        let mut gone = session(2, "Gone", TODAY);
        gone.archived = true;
        let mut list = SessionList::new(vec![session(1, "Here", TODAY), gone]);
        assert!(!list.open(SessionId(9)));
        assert!(!list.open(SessionId(2)));
        assert_eq!(list.open_id(), None);
        assert!(list.open(SessionId(1)));
        assert_eq!(list.open_session().map(|s| s.id), Some(SessionId(1)));
        assert!(list.archive(SessionId(1)));
        assert_eq!(list.open_id(), None);
        assert!(list.toggle_pin(SessionId(2)));
        assert!(!list.toggle_pin(SessionId(7)));
        list.start_new();
        assert_eq!(list.open_id(), None);
    }

    #[test]
    fn a_place_says_when_and_where() {
        assert_eq!(session(1, "Here", TODAY - 1).place_meta(TODAY), "Yesterday · jev-switch");
    }

    #[test]
    fn the_archive_is_a_list_of_its_own_and_sessions_come_back_from_it() {
        let mut list = SessionList::new(vec![session(1, "Here", TODAY), session(2, "Later", TODAY)]);
        assert!(list.archive(SessionId(2)));
        let query = Query::default();
        let main = list.view(&query, TODAY);
        assert_eq!((main.len(), main.archived), (1, 1));
        assert_eq!(main.archived_line().as_deref(), Some("Archived · 1"));
        list.set_show_archived(true);
        let archive = list.view(&query, TODAY);
        assert_eq!(archive.len(), 1);
        assert_eq!(list.sessions()[archive.groups[0].1[0].index].id, SessionId(2));
        assert_eq!(archive.archived_line().as_deref(), Some(BACK_TO_SESSIONS));
        assert!(list.unarchive(SessionId(2)));
        assert!(!list.unarchive(SessionId(9)));
        list.set_show_archived(false);
        assert_eq!(list.view(&query, TODAY).len(), 2);
        assert_eq!(RowAction::menu(true), [RowAction::Unarchive, RowAction::Export]);
    }

    #[test]
    fn upsert_keeps_newest_first() {
        let mut list = SessionList::new(vec![session(1, "Old", TODAY - 3), session(2, "Mid", TODAY - 1)]);
        list.upsert(session(1, "Old, renamed", TODAY));
        let order: Vec<u64> = list.sessions().iter().map(|s| s.id.0).collect();
        assert_eq!(order, vec![1, 2]);
        assert_eq!(list.sessions()[0].display_title(), "Old, renamed");
    }

    #[test]
    fn drawer_widths() {
        assert_eq!(drawer_width(360.0, true), 312.0);
        assert_eq!(drawer_width(519.0, true), 360.0);
        assert_eq!(drawer_width(720.0, false), 320.0);
    }

    #[test]
    fn row_menu_words() {
        assert_eq!(RowAction::Pin.label(true), "Unpin");
        let labels: Vec<_> = RowAction::ALL.iter().map(|a| a.label(false)).collect();
        assert_eq!(labels, ["Pin", "Rename…", "Tag…", "Export as Markdown", "Archive"]);
        assert_eq!(sessions_count(1), "1 session");
    }

    #[test]
    fn picker_drops_stale_listings_and_keeps_the_last_good_one() {
        let (mut picker, first) = FolderPicker::new(PathBuf::from("/home/r/src/jev-switch"));
        assert!(picker.loading());
        assert!(picker.listed(first, Ok(vec!["dashboard".into()])));
        let second = picker.enter("dashboard");
        assert_eq!(picker.path(), Path::new("/home/r/src/jev-switch/dashboard"));
        assert!(!picker.listed(first, Ok(vec!["stale".into()])));
        assert!(picker.loading());
        assert!(!picker.usable());
        assert!(picker.listed(second, Ok(vec!["src".into(), ".git".into(), "e2e".into(), "Static".into(), "scripts".into()])));
        let want: Vec<Arc<str>> = ["e2e", "scripts", "src", "Static"].into_iter().map(Arc::from).collect();
        assert_eq!(picker.folders(), want.as_slice());
        assert!(picker.usable());
        // A typed folder that fails keeps the last listing under the error.
        let third = picker.go(PathBuf::from("/nope"));
        assert!(picker.listed(third, Err(FolderError::NotFound)));
        assert_eq!(picker.error(), Some(FolderError::NotFound));
        assert_eq!(picker.folders(), want.as_slice());
        assert_eq!(picker.shown(), Path::new("/home/r/src/jev-switch/dashboard"));
        assert!(!picker.usable());
        // Rows and Up work from the listed folder, not the failed one.
        let fourth = picker.up();
        assert_eq!(picker.path(), Path::new("/home/r/src/jev-switch"));
        assert_eq!(picker.error(), None);
        assert!(fourth.is_some_and(|t| picker.listed(t, Ok(Vec::new()))));
        assert!(picker.folders().is_empty());
        assert_eq!(FolderError::Unreadable.message(), "Folder not found or unreadable.");
        let (mut root, _) = FolderPicker::new(PathBuf::from("/"));
        assert!(!root.can_go_up());
        assert_eq!(root.up(), None);
    }

    #[test]
    fn paths_read_short() {
        let home = Path::new("/home/r");
        assert_eq!(tilde(Path::new("/home/r/src/jev-switch"), Some(home)), "~/src/jev-switch");
        assert_eq!(tilde(Path::new("/home/r"), Some(home)), "~");
        assert_eq!(tilde(Path::new("/opt/x"), Some(home)), "/opt/x");
        assert_eq!(tilde(Path::new("/opt/x"), None), "/opt/x");
        assert_eq!(expand_tilde(" ~/src/x ", Some(home)), PathBuf::from("/home/r/src/x"));
        assert_eq!(expand_tilde("~", Some(home)), PathBuf::from("/home/r"));
        assert_eq!(expand_tilde("~other/x", Some(home)), PathBuf::from("~other/x"));
        assert_eq!(expand_tilde("~/x", None), PathBuf::from("~/x"));
        assert_eq!(expand_tilde("/opt", Some(home)), PathBuf::from("/opt"));
        assert_eq!(elide_left("~/src/jev-switch/dashboard", 40), "~/src/jev-switch/dashboard");
        assert_eq!(elide_left("/home/r/src/jev-switch/dashboard", 26), "…/src/jev-switch/dashboard");
        assert_eq!(elide_left("~/src/jev-switch/dashboard", 25), "…/jev-switch/dashboard");
        assert_eq!(elide_left("~/src/jev-switch/dashboard", 22), "…/jev-switch/dashboard");
        assert_eq!(elide_left("~/a/very-long-final-folder-name", 8), "…/very-long-final-folder-name");
    }

    #[test]
    fn rows_hold_their_places_under_the_pointer() {
        let shown = vec![session(1, "A", TODAY), session(2, "B", TODAY), session(3, "C", TODAY - 1)];
        // C had a turn (it would jump to the top), and D is new.
        let fresh = vec![session(3, "C", TODAY), session(4, "D", TODAY), session(1, "A", TODAY), session(2, "B", TODAY)];
        let held = SessionList::new(hold_order(&shown, fresh));
        let ids: Vec<u64> = held.sessions().iter().map(|s| s.id.0).collect();
        assert_eq!(ids, [4, 1, 2, 3]);
        assert_eq!(held.sessions()[3].last_active, TODAY - 1, "C stays in yesterday's group");
        assert_eq!(Activity::Waiting.words(), "Waiting for you");
    }
}
