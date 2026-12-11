//! Commands, skills and @-mentions in the composer, pure. Typing `/` at the start of the
//! message lists commands and then skills; typing `@` anywhere lists files and folders
//! (changed in this session first) and then sessions and agents. Each item says what it adds to
//! the context in tokens before it is inserted. A mistyped command is never sent, as in jev-code.
//!
//! The lists come from ports (`Commands`, `References`); this module ranks them against what was
//! typed, words every line, and decides what Tab, Enter and Ctrl Enter do.

use std::ops::Range;

use super::attachment::{Limits, Outgoing, Source as Content, Tray};
use super::context::tokens;
use super::transcript::Text;

/// The most rows either menu shows.
pub const MAX_ROWS: usize = 8;
/// Of those, the most that are files and folders in the @ menu (sessions and agents get the rest).
pub const MAX_FILES: usize = 5;
/// Characters to a token, until a turn measures the provider's own rate.
pub const BYTES_PER_TOKEN: u64 = 4;

/// The slash menu's section heads and the right-hand words.
pub const COMMANDS: &str = "Commands";
/// The skills' head.
pub const SKILLS: &str = "Skills";
/// A skill's instructions load when it is used, not before.
pub const SKILLS_NOTE: &str = "Loads when used";
/// The @ menu's first head.
pub const FILES: &str = "Files and folders";
/// The column of token counts.
pub const TOKENS: &str = "Tokens";
/// The @ menu's second head.
pub const SESSIONS: &str = "Sessions and agents";
/// The @ menu's footer note: what a mention costs is paid when you send.
pub const READ_WHEN_SENT: &str = "Read when you send";
/// A changed file's note.
pub const CHANGED: &str = "changed in this session";

/// The tokens a file of `bytes` adds.
pub fn estimate(bytes: u64) -> u64 {
    bytes.div_ceil(BYTES_PER_TOKEN)
}

/// Where a skill comes from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Source {
    /// The working folder's own.
    Project,
    /// Yours, in every folder.
    Personal,
    /// Added by a plugin.
    Plugin,
}

impl Source {
    /// "project", "personal", "plugin".
    pub fn label(self) -> &'static str {
        match self {
            Self::Project => "project",
            Self::Personal => "personal",
            Self::Plugin => "plugin",
        }
    }
}

/// Why an item cannot run right now, and the way to fix it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Unavailable {
    /// "Needs the Figma MCP server (off)".
    pub why: Text,
    /// What to open to fix it ("Settings").
    pub fix: Text,
}

/// What kind of item a slash line names.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ItemKind {
    /// A command of the app or the agent; `note` says how it runs ("runs in Plan"), or is empty.
    Command {
        /// How it runs.
        note: Text,
    },
    /// A skill: instructions that load into the turn when used.
    Skill {
        /// Where it comes from.
        source: Source,
        /// What it adds to the context.
        tokens: u64,
    },
}

/// A command or a skill, as the registry lists it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Item {
    /// "/review".
    pub name: Text,
    /// What it does.
    pub about: Text,
    /// A command or a skill.
    pub kind: ItemKind,
    /// The argument it takes, shown faint after the caret ("path or what to focus on").
    pub hint: Option<Text>,
    /// Why it cannot run right now.
    pub unavailable: Option<Unavailable>,
}

impl Item {
    /// A command that runs now.
    pub fn command(name: &str, about: &str, note: &str) -> Self {
        Self { name: name.into(), about: about.into(), kind: ItemKind::Command { note: note.into() }, hint: None, unavailable: None }
    }

    /// A skill that loads now.
    pub fn skill(name: &str, about: &str, source: Source, tokens: u64) -> Self {
        Self { name: name.into(), about: about.into(), kind: ItemKind::Skill { source, tokens }, hint: None, unavailable: None }
    }

    /// With the argument it takes.
    #[must_use]
    pub fn with_hint(mut self, hint: &str) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// With the reason it cannot run.
    #[must_use]
    pub fn unavailable(mut self, why: &str, fix: &str) -> Self {
        self.unavailable = Some(Unavailable { why: why.into(), fix: fix.into() });
        self
    }

    fn is_skill(&self) -> bool {
        matches!(self.kind, ItemKind::Skill { .. })
    }
}

/// What was typed after the slash, when the message starts with one and holds no space yet.
pub fn slash_query(text: &str) -> Option<&str> {
    text.strip_prefix('/').filter(|rest| !rest.contains(char::is_whitespace))
}

/// Where `query` sits in `name`, ignoring case (the match the menu underlines).
pub fn hit(name: &str, query: &str) -> Option<Range<usize>> {
    if query.is_empty() {
        return None;
    }
    let (lower, query) = (name.to_lowercase(), query.to_lowercase());
    // Lowercasing can change a letter's length: only trust a hit that lands on the original's
    // boundaries.
    let start = lower.find(&query)?;
    let end = start + query.len();
    (lower.len() == name.len() && name.is_char_boundary(start) && name.is_char_boundary(end)).then_some(start..end)
}

/// One row of the slash menu.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SlashRow {
    /// The item.
    pub item: Item,
    /// The match inside its name.
    pub hit: Option<Range<usize>>,
}

/// The slash menu for what was typed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Slash {
    /// The rows: commands, then skills.
    pub rows: Vec<SlashRow>,
    /// The highlighted row.
    pub selected: usize,
    /// How many items match (rows are capped at [`MAX_ROWS`]).
    pub matched: usize,
    /// How many items there are.
    pub total: usize,
}

impl Slash {
    /// The menu for `query` over `items`, `selected` highlighted (kept inside the rows).
    pub fn of(items: &[Item], query: &str, selected: usize) -> Self {
        let mut found: Vec<SlashRow> = items.iter().filter_map(|item| matches_name(item, query)).collect();
        let matched = found.len();
        // Commands first, then skills; each keeps the registry's order.
        found.sort_by_key(|row| row.item.is_skill());
        found.truncate(MAX_ROWS);
        let selected = selected.min(found.len().saturating_sub(1));
        Self { rows: found, selected, matched, total: items.len() }
    }

    /// The highlighted item.
    pub fn chosen(&self) -> Option<&Item> {
        self.rows.get(self.selected).map(|row| &row.item)
    }

    /// The highlight moved by `by` rows, wrapping.
    pub fn moved(&self, by: isize) -> usize {
        wrap(self.selected, by, self.rows.len())
    }

    /// The footer's right-hand words: "7 of 58 · commands and skills".
    pub fn count_line(&self) -> String {
        format!("{} of {} · commands and skills", self.matched, self.total)
    }
}

fn matches_name(item: &Item, query: &str) -> Option<SlashRow> {
    let range = hit(&item.name, query);
    (query.is_empty() || range.is_some()).then(|| SlashRow { item: item.clone(), hit: range })
}

fn wrap(at: usize, by: isize, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    (at as isize + by).rem_euclid(len as isize) as usize
}

/// The text Tab (or Enter) puts in the box for `item`: the name and a space for the argument.
pub fn complete(item: &Item) -> String {
    format!("{} ", item.name)
}

/// The word that starts a message that starts with a slash.
fn first_word(text: &str) -> Option<&str> {
    text.starts_with('/').then(|| text.split_whitespace().next().unwrap_or(text))
}

/// What the message's slash word is.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Check<'a> {
    /// The message does not start with a slash.
    Plain,
    /// A command or a skill the registry has.
    Known(&'a Item),
    /// Nothing by that name: never sent. `suggestion` is the closest name, when one is near.
    Unknown {
        /// What was typed ("/rewnd").
        typed: &'a str,
        /// What it may have meant.
        suggestion: Option<&'a Item>,
    },
}

/// Looks the message's slash word up in `items`. An empty registry knows nothing, so it blocks
/// nothing.
pub fn check<'a>(text: &'a str, items: &'a [Item]) -> Check<'a> {
    let Some(word) = first_word(text) else { return Check::Plain };
    if items.is_empty() {
        return Check::Plain;
    }
    match items.iter().find(|item| *item.name == *word) {
        Some(item) => Check::Known(item),
        None => Check::Unknown { typed: word, suggestion: closest(word, items) },
    }
}

/// The item whose name is within two edits of `typed`, nearest first.
fn closest<'a>(typed: &str, items: &'a [Item]) -> Option<&'a Item> {
    items.iter().map(|item| (distance(typed, &item.name), item)).filter(|(d, _)| *d <= 2).min_by_key(|(d, _)| *d).map(|(_, item)| item)
}

/// The edits (insert, delete, change, swap of neighbours) between two names.
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.to_lowercase().chars().collect(), b.to_lowercase().chars().collect());
    let mut rows = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in rows.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in rows[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (rows[i - 1][j] + 1).min(rows[i][j - 1] + 1).min(rows[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(rows[i - 2][j - 2] + 1);
            }
            rows[i][j] = best;
        }
    }
    rows[a.len()][b.len()]
}

/// A message that starts with a slash word nothing answers to is not sent.
pub fn blocks_send(text: &str, items: &[Item]) -> bool {
    matches!(check(text, items), Check::Unknown { .. })
}

/// The argument hint to show after the caret: the message is exactly a command's name and the
/// space after it.
pub fn argument_hint<'a>(text: &str, items: &'a [Item]) -> Option<&'a str> {
    let name = text.strip_suffix(' ')?;
    items.iter().find(|item| *item.name == *name).and_then(|item| item.hint.as_deref())
}

/// The no-match line: "No command or skill matches /rewnd. Did you mean /rewind? Tab takes it."
pub struct NoMatch {
    /// What was typed.
    pub typed: String,
    /// What it may have meant.
    pub suggestion: Option<Text>,
}

impl NoMatch {
    /// For a message `check` found unknown; `None` for any other.
    pub fn of(text: &str, items: &[Item]) -> Option<Self> {
        match check(text, items) {
            Check::Unknown { typed, suggestion } => Some(Self { typed: typed.to_owned(), suggestion: suggestion.map(|item| item.name.clone()) }),
            _ => None,
        }
    }
}

/// What the app itself does when a command runs; any other item is sent to the agent as written.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Run {
    /// Compacts the conversation (the context card's focus line takes the argument).
    Compact,
    /// Opens the context card.
    Context,
    /// Opens the model picker.
    Model,
    /// Starts a new session.
    NewSession,
    /// Opens the side chat, asking the argument when there is one (`/btw`).
    SideChat,
    /// Lists the commands and the keys above the box.
    Help,
    /// Starts a fresh session, as `/clear` does in Claude Code (the old one stays in the list).
    Clear,
}

impl Run {
    /// The command a name stands for, when the app runs it.
    pub fn of(name: &str) -> Option<Self> {
        match name {
            "/compact" => Some(Self::Compact),
            "/context" => Some(Self::Context),
            "/model" => Some(Self::Model),
            "/new" => Some(Self::NewSession),
            "/help" => Some(Self::Help),
            "/clear" => Some(Self::Clear),
            super::side_chat::COMMAND => Some(Self::SideChat),
            _ => None,
        }
    }

    /// Needs an idle session: it runs when the running turn ends.
    pub fn needs_idle(self) -> bool {
        matches!(self, Self::Compact | Self::NewSession | Self::Clear)
    }
}

/// The commands the app runs itself, for a registry that has no list of its own.
pub fn app_commands() -> Vec<Item> {
    vec![
        Item::command("/compact", "Summarise the conversation to free context", "").with_hint("what to keep"),
        Item::command("/context", "Show what the session holds and who can take the next turn", ""),
        Item::command("/model", "Choose the model for the next turns", ""),
        Item::command("/new", "Start a new session in this folder", ""),
        Item::command("/clear", "Start a fresh session; this one stays in the list", ""),
        Item::command("/help", "List the commands and the keys", ""),
        Item::command(super::side_chat::COMMAND, super::side_chat::ABOUT, "").with_hint(super::side_chat::HINT),
    ]
}

/// What /help lists: each command with what it does, and how many skills `/` also offers.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Help {
    /// The commands, by name and what they do, in the registry's order.
    pub commands: Vec<(Text, Text)>,
    /// How many skills there are besides.
    pub skills: usize,
}

impl Help {
    /// The help for a registry's `items`.
    pub fn of(items: &[Item]) -> Self {
        let commands = items.iter().filter(|item| matches!(item.kind, ItemKind::Command { .. })).map(|item| (item.name.clone(), item.about.clone())).collect();
        let skills = items.iter().filter(|item| matches!(item.kind, ItemKind::Skill { .. })).count();
        Self { commands, skills }
    }

    /// The line under the commands about the skills; `None` when there are none.
    pub fn skills_line(&self) -> Option<String> {
        match self.skills {
            0 => None,
            1 => Some("And 1 skill: type / to see it.".to_owned()),
            n => Some(format!("And {n} skills: type / to see them.")),
        }
    }
}

// ---------- @-mentions ----------

/// What an @ can point at.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// A file in the working folder.
    File,
    /// A folder in it, with its file count.
    Folder {
        /// Files in it, below it too.
        files: u32,
    },
    /// A past session; its summary is what is sent.
    Session,
    /// A running agent; its summary is what is sent.
    Agent {
        /// It is waiting for you.
        waiting: bool,
    },
}

/// Something an @ can insert.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Reference {
    /// What it is.
    pub kind: Kind,
    /// A path ("screens/Settings.svelte", "screens/settings/") or a title.
    pub label: Text,
    /// A session's or agent's provider ("Codex").
    pub provider: Text,
    /// When a session was last active ("2 days ago").
    pub when: Text,
    /// What it adds to the context; `None` when it cannot be told.
    pub tokens: Option<u64>,
    /// Changed in this session (files).
    pub changed: bool,
}

impl Reference {
    /// A file.
    pub fn file(path: &str, tokens: Option<u64>, changed: bool) -> Self {
        Self { kind: Kind::File, label: path.into(), provider: "".into(), when: "".into(), tokens, changed }
    }

    /// A folder (`path` ends with a slash).
    pub fn folder(path: &str, files: u32, tokens: Option<u64>) -> Self {
        Self { kind: Kind::Folder { files }, label: path.into(), provider: "".into(), when: "".into(), tokens, changed: false }
    }

    /// A past session.
    pub fn session(title: &str, provider: &str, when: &str, tokens: Option<u64>) -> Self {
        Self { kind: Kind::Session, label: title.into(), provider: provider.into(), when: when.into(), tokens, changed: false }
    }

    /// A running agent.
    pub fn agent(title: &str, provider: &str, waiting: bool, tokens: Option<u64>) -> Self {
        Self { kind: Kind::Agent { waiting }, label: title.into(), provider: provider.into(), when: "".into(), tokens, changed: false }
    }

    fn is_path(&self) -> bool {
        matches!(self.kind, Kind::File | Kind::Folder { .. })
    }

    /// The path's folder part, with its slash ("screens/"), and the name after it.
    pub fn split(&self) -> (&str, &str) {
        if !self.is_path() {
            return ("", &self.label);
        }
        let cut = self.label.trim_end_matches('/').rfind('/').map_or(0, |i| i + 1);
        self.label.split_at(cut)
    }

    /// The line beside the label: "changed in this session", "folder · 12 files",
    /// "Codex · 2 days ago · sends its summary", "DeepSeek · waiting for you".
    pub fn note(&self) -> String {
        match self.kind {
            Kind::File if self.changed => CHANGED.to_owned(),
            Kind::File => String::new(),
            Kind::Folder { files } => format!("folder · {files} {}", if files == 1 { "file" } else { "files" }),
            Kind::Session => format!("{} · {} · sends its summary", self.provider, self.when),
            Kind::Agent { waiting: true } => format!("{} · waiting for you", self.provider),
            Kind::Agent { waiting: false } => format!("{} · sends its summary", self.provider),
        }
    }

    /// What goes in the box: "@SettingsRow.svelte", "@screens/settings/", "@Settings v3 layout".
    pub fn token(&self) -> String {
        match self.kind {
            Kind::File => format!("@{}", self.split().1),
            _ => format!("@{}", self.label),
        }
    }

    /// The folder this file is in, as a mention (Ctrl Enter: the folder, not the one file).
    pub fn folder_of(&self) -> Option<Self> {
        let (dir, _) = self.split();
        (self.kind == Kind::File && !dir.is_empty()).then(|| Self::folder(dir, 0, None))
    }
}

/// One row of the @ menu.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MentionRow {
    /// What it points at.
    pub reference: Reference,
    /// The match inside the name after the folder part.
    pub hit: Option<Range<usize>>,
    /// It would push the session past what is left of the window (alert, and refused).
    pub too_big: bool,
}

/// The @ menu for what was typed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Mentions {
    /// Files and folders first, then sessions and agents.
    pub rows: Vec<MentionRow>,
    /// The highlighted row.
    pub selected: usize,
}

impl Mentions {
    /// The menu for `query` over `candidates`; `room` is what is left of the window (`None`:
    /// not known, nothing is refused). Files changed in this session come first, then the match
    /// in the name before the match elsewhere in the path.
    pub fn of<'a>(candidates: impl IntoIterator<Item = &'a Reference>, query: &str, room: Option<u64>, selected: usize) -> Self {
        let mut paths: Vec<(u8, &Reference, Option<Range<usize>>)> = Vec::new();
        let mut others: Vec<(&Reference, Option<Range<usize>>)> = Vec::new();
        for reference in candidates {
            if reference.is_path() {
                let (dir, name) = reference.split();
                let in_name = hit(name, query).map(|r| r.start + dir.len()..r.end + dir.len());
                let in_path = hit(&reference.label, query);
                if query.is_empty() || in_path.is_some() || subsequence(&reference.label, query) {
                    let rank = u8::from(!reference.changed) * 2 + u8::from(in_name.is_none());
                    paths.push((rank, reference, in_name));
                }
            } else if query.is_empty() || hit(&reference.label, query).is_some() {
                others.push((reference, hit(&reference.label, query)));
            }
        }
        paths.sort_by_key(|(rank, reference, _)| (*rank, matches!(reference.kind, Kind::Folder { .. }), reference.label.len()));
        let files = paths.len().min(MAX_FILES);
        let rest = MAX_ROWS - files;
        let row = |reference: &Reference, hit: Option<Range<usize>>| {
            let too_big = matches!((reference.tokens, room), (Some(t), Some(room)) if t > room);
            MentionRow { reference: reference.clone(), hit, too_big }
        };
        let rows: Vec<MentionRow> = paths
            .into_iter()
            .take(files)
            .map(|(_, r, h)| row(r, h))
            .chain(others.into_iter().take(rest).map(|(r, h)| row(r, h)))
            .collect();
        let selected = selected.min(rows.len().saturating_sub(1));
        Self { rows, selected }
    }

    /// The highlighted row.
    pub fn chosen(&self) -> Option<&MentionRow> {
        self.rows.get(self.selected)
    }

    /// The highlight moved by `by` rows, wrapping.
    pub fn moved(&self, by: isize) -> usize {
        wrap(self.selected, by, self.rows.len())
    }

    /// The index where sessions and agents start (the second section's head goes before it).
    pub fn others_start(&self) -> usize {
        self.rows.iter().position(|row| !row.reference.is_path()).unwrap_or(self.rows.len())
    }
}

/// Every letter of `query` appears in `path` in order, ignoring case.
fn subsequence(path: &str, query: &str) -> bool {
    let mut rest = path.chars().flat_map(char::to_lowercase);
    query.chars().flat_map(char::to_lowercase).all(|c| rest.any(|p| p == c))
}

/// The line under a row too big to send: "Too big to send whole. Mention files in it, or let
/// Claude search it."
pub fn too_big_line(provider: &str) -> String {
    format!("Too big to send whole. Mention files in it, or let {provider} search it.")
}

/// What is left of the window for a mention: 90% of the smallest window Auto may use, less what
/// the session already holds. `None` when either is not known.
pub fn room_left(smallest_window: Option<u64>, used: Option<u64>) -> Option<u64> {
    Some((smallest_window? / 100 * super::context::FULL_AT as u64).saturating_sub(used?))
}

/// An @ being typed: where it starts and what follows it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Typing<'a> {
    /// The byte offset of the `@`.
    pub at: usize,
    /// What was typed after it, up to the caret.
    pub query: &'a str,
}

/// The @ the caret is in the word of: an `@` at the start or after white space, then no white
/// space up to the caret.
pub fn mention_query(text: &str, caret: usize) -> Option<Typing<'_>> {
    let before = text.get(..caret)?;
    let word_start = before.rfind(char::is_whitespace).map_or(0, |i| i + before[i..].chars().next().map_or(1, char::len_utf8));
    let word = &before[word_start..];
    word.strip_prefix('@').map(|query| Typing { at: word_start, query })
}

/// A mention that was inserted: the token in the text and what it stands for.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Inserted {
    /// The token as written ("@SettingsRow.svelte").
    pub token: String,
    /// What it points at.
    pub reference: Reference,
}

/// The span a Backspace takes out whole: an inserted token (and the space after it) that ends
/// right before `caret`. The longest one wins.
pub fn token_before(inserted: &[Inserted], text: &str, caret: usize) -> Option<Range<usize>> {
    let before = text.get(..caret)?;
    inserted
        .iter()
        .filter_map(|i| {
            let body = before.strip_suffix(' ').unwrap_or(before);
            let start = body.len().checked_sub(i.token.len())?;
            (body.get(start..)? == i.token && (start == 0 || before[..start].ends_with(char::is_whitespace))).then_some(start..caret)
        })
        .min_by_key(|range| range.start)
}

/// Where the inserted tokens are in `text`, for drawing them as inline code (sorted, apart).
pub fn token_spans(inserted: &[Inserted], text: &str) -> Vec<Range<usize>> {
    let mut spans: Vec<Range<usize>> = Vec::new();
    for item in inserted {
        let mut from = 0;
        while let Some(at) = text[from..].find(&item.token).map(|i| i + from) {
            let end = at + item.token.len();
            let word_start = at == 0 || text[..at].ends_with(char::is_whitespace);
            let word_end = text[end..].chars().next().is_none_or(char::is_whitespace);
            if word_start && word_end {
                spans.push(at..end);
            }
            from = end;
        }
    }
    spans.sort_by_key(|s| s.start);
    spans.dedup_by(|b, a| b.start < a.end);
    spans
}

/// What sends with `text`: each inserted file or folder still in it, as a reference to its
/// path in the working folder (nothing is copied). Sessions and agents have no path.
pub fn outgoing(inserted: &[Inserted], text: &str) -> Vec<Outgoing> {
    let mut tray = Tray::new(Limits::DEFAULT);
    let mut seen: Vec<&str> = Vec::new();
    for item in inserted.iter().filter(|i| i.reference.is_path() && text.contains(&i.token)) {
        if !seen.contains(&&*item.reference.label) {
            seen.push(&item.reference.label);
            tray.reference(item.reference.label.clone());
        }
    }
    tray.take_for_send(true)
        .unwrap_or_default()
        .into_iter()
        .map(|attachment| {
            let source = Some(Content::Reference(attachment.name.clone()));
            Outgoing { attachment, source }
        })
        .collect()
}

/// The tokens a mention adds, as the menu's right-hand column writes them ("1.6k"); empty when
/// not known.
pub fn cost(reference: &Reference) -> String {
    reference.tokens.map(tokens).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items() -> Vec<Item> {
        vec![
            Item::command("/review", "Review uncommitted changes for bugs", "runs in Plan").with_hint("path or what to focus on"),
            Item::command("/rewind", "Go back", ""),
            Item::command("/model", "Pick a model", ""),
            Item::skill("/release-checklist", "Walk through docs", Source::Project, 1_800),
            Item::skill("/rust-refactor", "Split a module", Source::Personal, 2_400),
            Item::skill("/figma-handoff", "Hand off", Source::Project, 900).unavailable("Needs the Figma MCP server (off)", "Settings"),
        ]
    }

    #[test]
    fn help_and_clear_are_the_apps_own_and_help_lists_every_command() {
        assert_eq!(Run::of("/help"), Some(Run::Help));
        assert_eq!(Run::of("/clear"), Some(Run::Clear));
        assert!(Run::Clear.needs_idle() && !Run::Help.needs_idle(), "a fresh session waits for the turn; help does not");
        let ours: Vec<String> = app_commands().iter().map(|item| item.name.to_string()).collect();
        assert!(ours.contains(&"/help".to_owned()) && ours.contains(&"/clear".to_owned()));
        let help = Help::of(&items());
        let names: Vec<&str> = help.commands.iter().map(|(name, _)| &**name).collect();
        assert_eq!(names, ["/review", "/rewind", "/model"]);
        assert_eq!(help.skills_line().as_deref(), Some("And 3 skills: type / to see them."));
        assert_eq!(Help::of(&app_commands()).skills_line(), None);
    }

    #[test]
    fn a_slash_at_the_start_with_no_space_is_a_query() {
        assert_eq!(slash_query("/re"), Some("re"));
        assert_eq!(slash_query("/"), Some(""));
        assert_eq!(slash_query("/review path"), None);
        assert_eq!(slash_query("hello /re"), None);
    }

    #[test]
    fn the_slash_menu_lists_commands_then_skills_and_underlines_the_match() {
        let menu = Slash::of(&items(), "re", 0);
        let names: Vec<&str> = menu.rows.iter().map(|r| &*r.item.name).collect();
        assert_eq!(names, ["/review", "/rewind", "/release-checklist", "/rust-refactor"]);
        assert_eq!(menu.rows[0].hit, Some(1..3));
        assert_eq!(menu.rows[3].hit, Some(6..8));
        assert_eq!((menu.matched, menu.total), (4, 6));
        assert_eq!(menu.count_line(), "4 of 6 · commands and skills");
        assert_eq!(Slash::of(&items(), "", 0).rows.len(), 6);
        assert_eq!(Slash::of(&items(), "zzz", 0).rows.len(), 0);
    }

    #[test]
    fn the_highlight_wraps_and_stays_inside_the_rows() {
        let menu = Slash::of(&items(), "re", 0);
        assert_eq!(menu.moved(-1), 3);
        assert_eq!(Slash::of(&items(), "re", 3).moved(1), 0);
        assert_eq!(Slash::of(&items(), "re", 99).selected, 3);
        assert_eq!(Slash::of(&items(), "zzz", 5).selected, 0);
    }

    #[test]
    fn tab_completes_to_the_name_and_a_space_and_the_hint_follows() {
        let all = items();
        assert_eq!(complete(&all[0]), "/review ");
        assert_eq!(argument_hint("/review ", &all), Some("path or what to focus on"));
        assert_eq!(argument_hint("/review", &all), None);
        assert_eq!(argument_hint("/review x", &all), None);
        assert_eq!(argument_hint("/rewind ", &all), None);
    }

    #[test]
    fn a_mistyped_command_is_never_sent_and_the_closest_name_is_offered() {
        let all = items();
        assert!(matches!(check("/review", &all), Check::Known(_)));
        assert!(matches!(check("/review the diff", &all), Check::Known(_)));
        assert_eq!(check("hello", &all), Check::Plain);
        assert!(blocks_send("/rewnd", &all));
        assert!(!blocks_send("/rewind", &all));
        assert!(!blocks_send("/anything", &[]));
        let miss = NoMatch::of("/rewnd", &all);
        assert_eq!(miss.as_ref().map(|m| m.typed.as_str()), Some("/rewnd"));
        assert_eq!(miss.and_then(|m| m.suggestion).as_deref(), Some("/rewind"));
        assert!(NoMatch::of("/zzzzzzzz", &all).is_some_and(|m| m.suggestion.is_none()));
    }

    fn refs() -> Vec<Reference> {
        vec![
            Reference::file("components/SettingsRow.svelte", Some(900), false),
            Reference::file("screens/Settings.svelte", Some(1_600), true),
            Reference::file("stores/settings.svelte.ts", Some(400), true),
            Reference::folder("screens/settings/", 12, Some(14_000)),
            Reference::file("README.md", Some(100), false),
            Reference::session("Settings v3 layout", "Codex", "2 days ago", Some(2_100)),
            Reference::agent("Port settings store to runes", "DeepSeek", true, Some(1_200)),
        ]
    }

    #[test]
    fn mentions_put_changed_files_first_then_the_match_in_the_name_and_then_sessions() {
        let menu = Mentions::of(&refs(), "set", None, 0);
        let labels: Vec<&str> = menu.rows.iter().map(|r| &*r.reference.label).collect();
        assert_eq!(
            labels,
            ["screens/Settings.svelte", "stores/settings.svelte.ts", "components/SettingsRow.svelte", "screens/settings/", "Settings v3 layout", "Port settings store to runes"]
        );
        assert_eq!(menu.rows[0].hit, Some(8..11));
        assert_eq!(menu.others_start(), 4);
        assert!(Mentions::of(&refs(), "", None, 0).rows.len() <= MAX_ROWS);
    }

    #[test]
    fn a_row_bigger_than_the_room_left_is_refused() {
        let menu = Mentions::of(&refs(), "set", Some(10_000), 0);
        assert!(menu.rows.iter().any(|r| r.reference.label.ends_with("settings/") && r.too_big));
        assert!(menu.rows.iter().filter(|r| r.too_big).count() == 1);
        assert_eq!(room_left(Some(1_000_000), Some(296_000)), Some(604_000));
        assert_eq!(room_left(None, Some(1)), None);
        assert_eq!(too_big_line("Claude"), "Too big to send whole. Mention files in it, or let Claude search it.");
    }

    #[test]
    fn references_word_their_lines() {
        let all = refs();
        assert_eq!(all[1].note(), "changed in this session");
        assert_eq!(all[3].note(), "folder · 12 files");
        assert_eq!(all[5].note(), "Codex · 2 days ago · sends its summary");
        assert_eq!(all[6].note(), "DeepSeek · waiting for you");
        assert_eq!(all[1].split(), ("screens/", "Settings.svelte"));
        assert_eq!(all[3].split(), ("screens/", "settings/"));
        assert_eq!(all[1].token(), "@Settings.svelte");
        assert_eq!(all[3].token(), "@screens/settings/");
        assert_eq!(all[5].token(), "@Settings v3 layout");
        assert_eq!(all[1].folder_of().map(|f| f.label), Some("screens/".into()));
        assert_eq!(all[4].folder_of(), None);
        assert_eq!(cost(&all[0]), "0.9k");
    }

    #[test]
    fn an_at_in_the_word_before_the_caret_opens_the_menu() {
        assert_eq!(mention_query("Use @set", 8), Some(Typing { at: 4, query: "set" }));
        assert_eq!(mention_query("@", 1), Some(Typing { at: 0, query: "" }));
        assert_eq!(mention_query("a@b", 3), None);
        assert_eq!(mention_query("Use @set now", 12), None);
        assert_eq!(mention_query("Use @set now", 8), Some(Typing { at: 4, query: "set" }));
        assert_eq!(mention_query("héé @x", 8), Some(Typing { at: 6, query: "x" }));
        assert_eq!(mention_query("x", 9), None);
    }

    #[test]
    fn what_is_still_in_the_text_goes_with_the_message_as_a_reference() {
        let all = refs();
        let inserted = vec![
            Inserted { token: all[1].token(), reference: all[1].clone() },
            Inserted { token: all[5].token(), reference: all[5].clone() },
            Inserted { token: all[0].token(), reference: all[0].clone() },
        ];
        let sent = outgoing(&inserted, "Look at @Settings.svelte and @Settings v3 layout");
        assert_eq!(sent.len(), 1);
        assert_eq!(&*sent[0].attachment.name, "screens/Settings.svelte");
        assert_eq!(sent[0].source, Some(Content::Reference("screens/Settings.svelte".into())));
        assert!(outgoing(&inserted, "nothing").is_empty());
    }

    #[test]
    fn backspace_takes_an_inserted_token_whole_and_tokens_are_found_in_the_text() {
        let all = refs();
        let inserted = vec![Inserted { token: all[0].token(), reference: all[0].clone() }, Inserted { token: all[5].token(), reference: all[5].clone() }];
        let text = "Use @SettingsRow.svelte and @Settings v3 layout ";
        assert_eq!(token_before(&inserted, text, text.len()), Some(28..text.len()));
        assert_eq!(token_before(&inserted, text, 24), Some(4..24));
        assert_eq!(token_before(&inserted, text, 10), None);
        assert_eq!(token_before(&inserted, "x", 5), None);
        assert_eq!(token_spans(&inserted, text), vec![4..23, 28..47]);
        assert_eq!(token_spans(&inserted, "@SettingsRow.svelteX"), Vec::<Range<usize>>::new());
    }

    #[test]
    fn tokens_of_a_file_are_four_bytes_each() {
        assert_eq!(estimate(0), 0);
        assert_eq!(estimate(1), 1);
        assert_eq!(estimate(6_400), 1_600);
    }
}
