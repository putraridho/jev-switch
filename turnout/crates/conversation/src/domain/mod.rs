//! Pure Turnout conversation, turn, step, log, composer, attachment, preview and menu domain models.

pub mod markdown;

use turnout_kit::{ButtonVariant, IconName, ProviderMark, Status};

/// State of a single step row inside an expanded `StepBar`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepState {
    /// Completed step (`✓`).
    Done,
    /// Currently running step.
    Current,
    /// Step that stopped on failure.
    Failed,
    /// Step waiting on user input.
    Needs,
    /// Upcoming step (`○`).
    Next,
}

/// One row inside an open `StepBar`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepListEntry {
    /// Folded summary row (`45 steps done`, `71 more steps`).
    Summary {
        /// Summary text.
        text: String,
        /// Draws the leading done checkmark when true.
        done: bool,
    },
    /// Numbered step row.
    Row {
        /// 1-based step index.
        n: u32,
        /// Step description.
        label: String,
        /// Step execution state.
        state: StepState,
        /// Optional elapsed duration (`0:42`).
        time: String,
    },
}

/// Model of a turn's `StepBar`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepBarSpec {
    /// Active 1-based step index.
    pub step: u32,
    /// Total planned steps.
    pub total: u32,
    /// Current step title.
    pub label: String,
    /// Overall bar state (`Working`, `Needs`, `Failed`, `Done`).
    pub state: Status,
    /// Optional trailing monospace command or status note.
    pub detail: String,
    /// Whether the step list is expanded below the bar.
    pub open: bool,
    /// Rows shown when `open` is true.
    pub items: Vec<StepListEntry>,
}

/// Inline prose fragment inside `AssistantText`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InlineSpan {
    /// Plain body text.
    Text(String),
    /// Monospace inline code chip (`TurnoutCode`).
    Code(String),
}

/// Status prefix of a line inside a `LogBlock`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogStatus {
    /// Green `ok` prefix.
    Ok,
    /// Red `fail` prefix.
    Fail,
    /// Muted `…` summary prefix.
    More,
    /// Indented detail note (`TurnoutLogNote` / `TurnoutFailDetail`).
    Note,
}

/// One line inside a `LogBlock`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogLineSpec {
    /// Status prefix kind.
    pub status: LogStatus,
    /// Line text.
    pub text: String,
}

/// Model of a terminal/test `LogBlock`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogBlockSpec {
    /// Optional header command/summary title.
    pub title: String,
    /// Uses the coral failure border and dot when true.
    pub failed: bool,
    /// Output lines.
    pub lines: Vec<LogLineSpec>,
}

/// Model of a changed-file chip (`FileChip`) under a turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileChipSpec {
    /// Relative file path.
    pub path: String,
    /// Lines added.
    pub add: u32,
    /// Lines removed.
    pub del: u32,
}

/// Model of a quick action button (`TurnoutButton`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ButtonSpec {
    /// Button text.
    pub label: String,
    /// Visual style variant.
    pub variant: ButtonVariant,
}

/// Hover action chip under a finished or stopped turn (`TurnoutActionChip`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionChipSpec {
    /// Action label (`Copy`, `Put files back to before this turn`).
    pub label: String,
    /// Leading dot-matrix icon.
    pub icon: IconName,
    /// Highlighted as hovered/active.
    pub active: bool,
}

/// Row of hover actions and optional tooltip beneath a turn (`TurnoutTurnActions`).
#[derive(Clone, Debug, PartialEq)]
pub struct TurnActionsSpec {
    /// Action chips.
    pub chips: Vec<ActionChipSpec>,
    /// Optional timestamp (`4:33 PM`).
    pub time: String,
    /// Optional floating explanation card text.
    pub tip: String,
    /// Left offset in px of the floating explanation card.
    pub tip_left: f32,
}

/// One row inside an expanded mid-turn model-switch explanation (`TurnoutDetailRow`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DetailRowSpec {
    /// Optional elapsed time (`0:38`).
    pub time: String,
    /// Provider or model name (empty for a plain sentence).
    pub name: String,
    /// Description text.
    pub text: String,
    /// Optional trailing monospace snippet.
    pub code: String,
    /// Optional trailing link action (`Log in`).
    pub action: String,
}

/// Titled section inside `TurnoutSwitchDetails`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DetailSectionSpec {
    /// Section heading (`What happened`, `Why DeepSeek`).
    pub title: String,
    /// Detail rows.
    pub rows: Vec<DetailRowSpec>,
}

/// Expanded details panel under `TurnoutSwitchNote`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwitchDetailsSpec {
    /// Grouped sections.
    pub sections: Vec<DetailSectionSpec>,
    /// Footer policy sentence.
    pub footer: String,
    /// Trailing footer action (`Change`).
    pub action: String,
}

/// One provider attempt row inside `TurnoutFailCard`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttemptRowSpec {
    /// Provider/model name.
    pub name: String,
    /// Failure or skip reason.
    pub reason: String,
    /// True when skipped (`—`), false when failed (`×`).
    pub skipped: bool,
}

/// Red failure summary card when every eligible model failed (`TurnoutFailCard`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailCardSpec {
    /// Card headline.
    pub title: String,
    /// Card body explanation.
    pub text: String,
    /// Per-provider attempt history.
    pub attempts: Vec<AttemptRowSpec>,
    /// Recovery buttons.
    pub actions: Vec<ButtonSpec>,
}

/// Header of an assistant turn or mid-turn takeover.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TurnHeaderKind {
    /// Standard model header (`TurnHeader` / `TurnoutModelTurnHeader`).
    Model {
        /// Provider logo mark.
        mark: ProviderMark,
        /// Display name (`Codex`, `DeepSeek`).
        name: String,
        /// Elapsed duration (`0:42`).
        time: String,
        /// Optional status badge (`None` omits the status dot and label).
        state: Option<Status>,
    },
    /// Orchestrating lead-model header (`TurnoutLeadHeader`).
    Lead {
        /// Lead model display name (`Claude Opus`).
        name: String,
        /// Role phrase (`plans and checks`).
        role: String,
        /// Elapsed duration (`3:12`).
        time: String,
        /// Status label (`Orchestrating`).
        label: String,
        /// Reasoning note underneath.
        note: String,
    },
}

/// One vertical block inside an assistant `Turn`.
#[derive(Clone, Debug, PartialEq)]
pub enum TurnBlock {
    /// Model or orchestrating lead header.
    Header(TurnHeaderKind),
    /// Multi-step progress bar.
    StepBar(StepBarSpec),
    /// Assistant prose paragraph with inline code spans.
    Prose {
        /// Ordered text and code fragments.
        spans: Vec<InlineSpan>,
        /// Appends the streaming block cursor when true.
        streaming: bool,
    },
    /// Rich Markdown blocks for live assistant replies.
    Markdown {
        /// Parsed Markdown blocks.
        blocks: Vec<markdown::MarkdownBlock>,
        /// Appends the streaming block cursor when true.
        streaming: bool,
    },
    /// Calm animated thinking line while the model reasons before streaming prose.
    Thinking(String),
    /// Monospace terminal/test log card.
    Log(LogBlockSpec),
    /// Co-presence terminal event row (`TurnoutTerminalEvent`).
    TerminalEvent {
        /// Prefix text (`You allowed`).
        text: String,
        /// Command executed (`cargo test -p parser`).
        command: String,
        /// Suffix text (`in the terminal`).
        after: String,
        /// Green outcome text (`14 passed`).
        result: String,
        /// Timestamp (`6:47 PM`).
        time: String,
    },
    /// Row of recovery/reply buttons (`TurnoutReplyActions` / `TurnoutButtonRow` / `TurnoutActionRow`).
    ReplyActions {
        /// Dims the buttons once the user has moved on.
        dimmed: bool,
        /// Buttons in the row.
        buttons: Vec<ButtonSpec>,
    },
    /// Row of changed-file chips (`FileRow`).
    Files(Vec<FileChipSpec>),
    /// Mid-turn model switch divider line (`TurnoutSwitchNote`).
    SwitchNote {
        /// Explanation sentence.
        text: String,
        /// Whether `SwitchDetails` is open below.
        open: bool,
    },
    /// Expanded mid-turn model switch breakdown (`TurnoutSwitchDetails`).
    SwitchDetails(SwitchDetailsSpec),
    /// Terminal turn failure card (`TurnoutFailCard`).
    FailCard(FailCardSpec),
    /// Hover action chips below a turn (`TurnoutTurnActions`).
    TurnActions(TurnActionsSpec),
}

/// Attachment category controlling tile art and monospace styling (`parts-composer.tsx`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachKind {
    /// Screenshot or image.
    Image,
    /// Screen recording or video.
    Video,
    /// PDF or document.
    Doc,
    /// External source code file.
    Code,
    /// Log or plain text output.
    Log,
    /// Generic file.
    File,
    /// Directory path.
    Folder,
    /// Long pasted text snippet.
    Paste,
    /// `@`-mentioned workspace file.
    Mention,
    /// Image still staging/uploading.
    Adding,
    /// Unreadable attachment error state.
    Failed,
}

impl AttachKind {
    /// Corresponding dot-matrix icon for non-thumbnail tiles.
    pub const fn icon(self) -> IconName {
        match self {
            Self::Image | Self::Adding => IconName::Image,
            Self::Video => IconName::Video,
            Self::Doc | Self::File => IconName::FileText,
            Self::Code => IconName::File,
            Self::Log => IconName::Log,
            Self::Folder => IconName::Folder,
            Self::Paste => IconName::Clipboard,
            Self::Mention => IconName::At,
            Self::Failed => IconName::Failed,
        }
    }

    /// Whether the attachment filename renders in monospace (`DM Mono`).
    pub const fn uses_mono_name(self) -> bool {
        matches!(self, Self::Code | Self::Log | Self::File | Self::Folder | Self::Mention)
    }
}

/// Visual tile kind in a sent message (`TurnoutMediaTile`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaKind {
    /// Screenshot thumbnail.
    Image,
    /// Video tile with play badge and duration.
    Video,
    /// Mini bar-chart preview tile.
    Chart,
}

/// One attachment item inside a `TurnoutSentRow`.
#[derive(Clone, Debug, PartialEq)]
pub enum SentItem {
    /// Large media thumbnail (`TurnoutMediaTile`).
    MediaTile {
        /// Media preview type.
        kind: MediaKind,
        /// Tile width in px.
        width: f32,
        /// Tile height in px.
        height: f32,
        /// Duration text for video (`0:42`).
        duration: String,
        /// Optional local filesystem path for rendering a real image preview.
        path: Option<String>,
    },
    /// Compact one-line attachment pill (`TurnoutAttachmentPill`).
    Pill {
        /// Attachment kind.
        kind: AttachKind,
        /// Displayed (possibly truncated) filename.
        name: String,
        /// Optional size note (`2.1 KB`).
        meta: String,
        /// Full filename shown in tooltip when `hovered`.
        full: String,
        /// Whether pointer hover styling and tooltip are active.
        hovered: bool,
    },
    /// Overflow count pill (`+8 more`).
    MoreChip {
        /// Count text.
        label: String,
        /// Shows trailing down-chevron when true.
        open: bool,
    },
}

/// Top-level item inside the center `Conversation` column.
#[derive(Clone, Debug, PartialEq)]
pub enum ConversationItem {
    /// Session serif heading (`SessionHeading` or `TurnoutSessionTitle` when `menu_open` is `Some`).
    Heading {
        /// Session title.
        title: String,
        /// Started timestamp (`Started 4:31 PM`).
        started: String,
        /// `Some(open)` renders the trailing `⋯` session menu button (`TurnoutSessionTitle`).
        menu_open: Option<bool>,
    },
    /// One-line routing rationale (`RoutingNote` / `TurnoutModelRoutingNote`).
    RoutingNote {
        /// Provider logo mark.
        mark: ProviderMark,
        /// Explanation sentence.
        text: String,
    },
    /// Co-presence label above a terminal-authored user prompt (`TurnoutFromTerminal`).
    FromTerminal {
        /// Timestamp (`6:52 PM`).
        time: String,
    },
    /// Right-aligned user message bubble (`UserMessage`).
    UserMessage(String),
    /// Right-aligned user message with attachment rows and timestamp (`TurnoutSentMessage`).
    SentMessage {
        /// Rows of sent media tiles and pills.
        rows: Vec<Vec<SentItem>>,
        /// Prompt text.
        text: String,
        /// Timestamp/count line beneath the bubble.
        meta: String,
    },
    /// Assistant turn (`Turn`).
    Turn(Vec<TurnBlock>),
    /// Live one-line activity indicator (`TurnoutWorkingLine`).
    WorkingLine {
        /// Activity prefix (`Codex is changing`).
        text: String,
        /// Monospace target (`src/parser.rs`).
        code: String,
    },
    /// Quiet explainer banner (`TurnoutInfoNote`).
    InfoNote {
        /// Leading icon.
        icon: IconName,
        /// Short bold/secondary title.
        title: String,
        /// Body sentence.
        text: String,
    },
}

/// One queued message waiting inside `TurnoutQueueList`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueuedItemSpec {
    /// 1-based queue position.
    pub n: u32,
    /// Queued prompt text.
    pub text: String,
    /// Highlighted with edit/remove buttons when true.
    pub active: bool,
}

/// Two-line attachment card inside the composer (`TurnoutAttachment`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComposerAttachment {
    /// Attachment category.
    pub kind: AttachKind,
    /// Display name.
    pub name: String,
    /// Metadata subtitle (`Image · 214 KB`).
    pub meta: String,
    /// Upload progress percentage (`0..=100`) when `kind == AttachKind::Adding`.
    pub progress: u8,
    /// Optional local filesystem path for rendering a real thumbnail.
    pub path: Option<String>,
}

/// Compact single-line attachment pill (`TurnoutAttachmentPill`).
#[derive(Clone, Debug, PartialEq)]
pub struct AttachmentPillSpec {
    /// Attachment category.
    pub kind: AttachKind,
    /// Display name.
    pub name: String,
    /// Optional metadata note.
    pub meta: String,
    /// Shows trailing `×` icon when true.
    pub removable: bool,
    /// Optional max width in px before ellipsis truncation.
    pub max_width: Option<f32>,
    /// Full filename for tooltip.
    pub full: String,
    /// Hovered highlight state.
    pub hovered: bool,
}

/// One multiple-choice option inside `TurnoutQuestionCard`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChoiceSpec {
    /// Option label.
    pub label: String,
    /// Checked state.
    pub checked: bool,
    /// Optional trailing hint (`Recommended`).
    pub hint: String,
    /// Dashed "type your own" row when true.
    pub other: bool,
}

/// Content slotted above the text input inside `TurnoutComposer`.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum ComposerTop {
    /// Nothing above the text input.
    #[default]
    None,
    /// Wrapping two-line attachment cards (`2.3`).
    Attachments(Vec<ComposerAttachment>),
    /// Horizontally scrolling single-line attachment pill row (`2.4`).
    AttachmentRow {
        /// Count and total size label (`14 attachments · 41 MB`).
        label: String,
        /// Visible pills.
        pills: Vec<AttachmentPillSpec>,
        /// Normalized scroll offset (`0.0..=1.0`).
        scroll: f32,
        /// Normalized scrollbar thumb width (`0.0..=1.0`).
        thumb: f32,
        /// Optional hovered full-filename tooltip above the row.
        tip: String,
        /// Tooltip horizontal offset in px.
        tip_x: f32,
    },
    /// Waiting message queue (`3.4`).
    Queue {
        /// Active model name (`Codex`).
        who: String,
        /// Total queued count.
        count: u32,
        /// Queued prompts.
        items: Vec<QueuedItemSpec>,
    },
    /// Expanded command approval story under `ApprovalBar` (`4.1`).
    ApprovalDetail {
        /// Shell command (`cargo test -p parser`).
        command: String,
        /// Working folder and effect summary.
        where_note: String,
        /// Rationale line (`Why: ...`).
        why: String,
        /// Standing-rule button text (`Always allow cargo test here`).
        always: String,
        /// Terminal co-presence note.
        note: String,
    },
    /// Stacked narrow-window command approval card (`1.4`).
    ApprovalCard {
        /// Model requesting approval.
        who: String,
        /// Shell command.
        command: String,
        /// Safety note.
        note: String,
        /// Primary allow label.
        allow: String,
        /// Standing allow label.
        always: String,
        /// Deny label.
        deny: String,
    },
    /// Structured AI question card (`4.2`).
    QuestionCard {
        /// Model asking the question.
        who: String,
        /// Question prompt.
        question: String,
        /// Selection hint (`Pick any`).
        hint: String,
        /// Current question index (1-based).
        step: u32,
        /// Total questions in set.
        total: u32,
        /// Co-presence note.
        note: String,
        /// Multiple-choice rows.
        choices: Vec<ChoiceSpec>,
    },
}

/// Complete state of `TurnoutComposer`.
#[derive(Clone, Debug, PartialEq)]
pub struct ComposerSpec {
    /// Placeholder shown when `text` is empty.
    pub placeholder: String,
    /// Typed text in the composer.
    pub text: String,
    /// Provider icon on the model trigger.
    pub provider: ProviderMark,
    /// Model trigger label (`Codex`, `Auto`, `DeepSeek`, `GPT-6.1 Sol · High`).
    pub model: String,
    /// Active mode in `Ask | Edit | Plan | Auto`.
    pub mode: String,
    /// Shows `Stop` and `Queue` buttons instead of `Send` when true.
    pub running: bool,
    /// Number of queued messages (`Queue · N` when `> 0`).
    pub queued: u32,
    /// `Some((who, command))` draws the amber `ApprovalBar` across the top of the composer.
    pub approval: Option<(String, String)>,
    /// Context fullness percentage (`0..=100`).
    pub percent: u8,
    /// Optional content slotted above the text area.
    pub top: ComposerTop,
}

impl Default for ComposerSpec {
    fn default() -> Self {
        Self {
            placeholder: "Ask Codex anything…".to_owned(),
            text: String::new(),
            provider: ProviderMark::Codex,
            model: "Codex".to_owned(),
            mode: "Ask".to_owned(),
            running: false,
            queued: 0,
            approval: None,
            percent: 62,
            top: ComposerTop::None,
        }
    }
}

/// One delegated helper worker row inside `TurnoutWorkersPanel` (`3.5`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkerRowSpec {
    /// Delegated part name (`Lexer`, `Parser`, `CLI`).
    pub part: String,
    /// Worker model name (`Codex`, `DeepSeek`, `Grok`, `Antigravity`).
    pub model: String,
    /// Optional provider logo mark (`Claude` / `Codex`).
    pub provider: Option<ProviderMark>,
    /// Worker status (`Working`, `Done`, `Failed`).
    pub status: Status,
    /// Current activity or error summary.
    pub text: String,
    /// Lines added.
    pub add: u32,
    /// Lines removed.
    pub del: u32,
    /// Elapsed time (`1:40`).
    pub time: String,
}

/// Attached orchestration workers panel docked above `TurnoutComposer` (`3.5`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkersPanelSpec {
    /// Panel title (`Workers`).
    pub label: String,
    /// Status summary (`1 done · 2 running · 1 replaced`).
    pub summary: String,
    /// Right-aligned merge policy note.
    pub note: String,
    /// Worker rows.
    pub rows: Vec<WorkerRowSpec>,
}

/// Footer bar beneath the composer (`Effort High` + `Orchestrate` toggle).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionBarSpec {
    /// Effort level label (`High`).
    pub effort: String,
    /// Whether `Orchestrate` is toggled on.
    pub orchestrate: bool,
}

/// Complete model of the center conversation + composer column (`Center`).
#[derive(Clone, Debug, PartialEq)]
pub struct CenterColumnModel {
    /// Conversation entries from top to bottom.
    pub items: Vec<ConversationItem>,
    /// Optional attached workers panel above the composer.
    pub workers: Option<WorkersPanelSpec>,
    /// Bottom composer state.
    pub composer: ComposerSpec,
    /// Optional effort + orchestrate footer bar beneath the composer.
    pub session_bar: Option<SessionBarSpec>,
}

/// Row inside `TurnoutCommandMenu` (`2.1 · Command menu`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandMenuEntry {
    /// Section group label (`This chat`, `Model`, `Changes`, `Project`).
    Group(String),
    /// Slash command item.
    Command {
        /// Human-readable description.
        label: String,
        /// Optional muted subtitle.
        hint: String,
        /// Monospace slash command (`/compact`).
        command: String,
        /// Highlighted active row.
        active: bool,
    },
}

/// Model of the floating slash-command menu (`2.1 · Command menu`).
#[derive(Clone, Debug, PartialEq)]
pub struct CommandMenuModel {
    /// Menu width in px (`520`).
    pub width: f32,
    /// Menu height in px (`600`).
    pub height: f32,
    /// Header title (`Commands`).
    pub title: String,
    /// Header hint (`Type to filter`).
    pub hint: String,
    /// Space-separated key hints (`↑↓ Enter Esc`).
    pub keys: String,
    /// Footer text.
    pub footer: String,
    /// Footer shortcut label (`Also opens with`).
    pub footer_label: String,
    /// Footer shortcut keys (`⌘K`).
    pub footer_keys: String,
    /// Menu entries.
    pub entries: Vec<CommandMenuEntry>,
}

/// Tone of a terminal screenshot line inside `TurnoutTerminalShot` (`3.2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TermTone {
    /// Primary ink.
    Plain,
    /// Muted ink.
    Dim,
    /// Faint ink.
    Faint,
    /// Failure coral ink.
    Failed,
}

/// One line inside `TurnoutTerminalShot`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TermLineSpec {
    /// Monospace line content.
    pub text: String,
    /// Foreground tone.
    pub tone: TermTone,
    /// Appends block cursor when true.
    pub cursor: bool,
}

/// Thumbnail item in the bottom strip of `TurnoutPreview`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewThumbSpec {
    /// Attachment kind.
    pub kind: AttachKind,
    /// Short extension/filename label (`.log`, `lexer.rs`).
    pub label: String,
    /// Currently viewed item.
    pub selected: bool,
}

/// Full-window attachment lightbox (`3.2 · Attachment preview`).
#[derive(Clone, Debug, PartialEq)]
pub struct AttachmentPreviewModel {
    /// Overlay width in px (`1438`).
    pub width: f32,
    /// Overlay height in px (`854`).
    pub height: f32,
    /// Attachment kind.
    pub kind: AttachKind,
    /// Filename (`Screenshot 4.38 PM.png`).
    pub name: String,
    /// Metadata line (`214 KB · 1 of 3 · sent to Codex at 4:38 PM`).
    pub meta: String,
    /// Previous button enabled.
    pub has_prev: bool,
    /// Next button enabled.
    pub has_next: bool,
    /// Terminal shot width (`860`).
    pub shot_width: f32,
    /// Terminal shot height (`400`).
    pub shot_height: f32,
    /// Terminal lines inside the previewed screenshot.
    pub lines: Vec<TermLineSpec>,
    /// Bottom filmstrip thumbnails.
    pub thumbs: Vec<PreviewThumbSpec>,
}

/// Maximum number of attachments carried by one message (matches `jev-chat-io`).
pub const MAX_ATTACHMENTS: usize = 10;

/// Line count at or above which pasted text becomes a `"Pasted text"` attachment chip.
pub const LONG_PASTE_LINES: usize = 30;

/// Byte count at or above which pasted text becomes a `"Pasted text"` attachment chip.
pub const LONG_PASTE_BYTES: usize = 2_500;

/// Whether `text` pasted into the composer is long enough to become a `"Pasted text"` chip
/// rather than inline draft text.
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
        let path = match decoded.as_bytes() {
            [b'/', drive, b':', b'/', ..] if drive.is_ascii_alphabetic() => decoded[1..].to_owned(),
            _ => decoded,
        };
        paths.push(path);
    }
    (!paths.is_empty()).then_some(paths)
}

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

/// Parses newline-separated absolute filesystem paths (plain, single/double-quoted, or shell
/// backslash-escaped, such as Finder's `Copy as Pathname` or terminal-dragged paths). Returns
/// `Some` only when there is at least one path and every non-empty line looks like an absolute
/// path.
pub fn parse_pasted_paths(text: &str) -> Option<Vec<String>> {
    let mut paths = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let unquoted = if (trimmed.starts_with('\'') && trimmed.ends_with('\'') && trimmed.len() >= 2)
            || (trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2)
        {
            trimmed[1..trimmed.len() - 1].to_owned()
        } else {
            unescape_shell_path(trimmed)
        };
        if !looks_like_absolute_path(&unquoted) {
            return None;
        }
        paths.push(unquoted);
    }
    (!paths.is_empty()).then_some(paths)
}

fn unescape_shell_path(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            if let Some(next) = chars.next() {
                if matches!(next, ' ' | '\'' | '"' | '(' | ')' | '[' | ']' | '&' | ';' | '#' | '$' | '\\') {
                    out.push(next);
                } else {
                    out.push(ch);
                    out.push(next);
                }
            } else {
                out.push(ch);
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn looks_like_absolute_path(s: &str) -> bool {
    if s.starts_with('/') && s.len() > 1 {
        return true;
    }
    matches!(
        s.as_bytes(),
        [drive, b':', b'\\' | b'/', ..] if drive.is_ascii_alphabetic()
    )
}

/// Formats a file size in decimal units (`840 B`, `18 KB`, `1.2 MB`, `3.4 GB`).
pub fn format_attachment_size(bytes: u64) -> String {
    if bytes < 1_000 {
        return format!("{bytes} B");
    }
    let (unit, scale) = if bytes < 999_500 {
        ("KB", 1_000.0)
    } else if bytes < 999_500_000 {
        ("MB", 1_000_000.0)
    } else {
        ("GB", 1_000_000_000.0)
    };
    let value = (bytes as f64) / scale;
    if value < 10.0 && unit != "KB" {
        let rounded = (value * 10.0).round() / 10.0;
        if (rounded - rounded.round()).abs() < f64::EPSILON {
            format!("{} {unit}", rounded.round() as u64)
        } else {
            format!("{rounded:.1} {unit}")
        }
    } else {
        format!("{} {unit}", value.round() as u64)
    }
}

/// Classifies an attachment filename and metadata into its display [`AttachKind`].
pub fn attach_kind_for_name(name: &str, is_image: bool, is_pasted: bool, is_folder: bool) -> AttachKind {
    if is_folder {
        return AttachKind::Folder;
    }
    if is_pasted {
        return AttachKind::Paste;
    }
    if is_image {
        return AttachKind::Image;
    }
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "tiff" | "tif" => AttachKind::Image,
        "mp4" | "mov" | "webm" | "mkv" | "avi" | "m4v" => AttachKind::Video,
        "pdf" | "doc" | "docx" | "rtf" | "odt" | "pages" | "md" | "markdown" => AttachKind::Doc,
        "log" | "txt" | "out" | "err" => AttachKind::Log,
        "rs" | "ts" | "tsx" | "js" | "jsx" | "py" | "go" | "java" | "kt" | "c" | "cc" | "cpp" | "h" | "hpp" | "rb"
        | "php" | "swift" | "sh" | "zsh" | "bash" | "toml" | "yaml" | "yml" | "json" | "xml" | "html" | "css"
        | "scss" | "sql" | "nix" | "lua" | "zig" | "ex" | "exs" | "hs" | "ml" | "cs" | "dart" => AttachKind::Code,
        _ => AttachKind::File,
    }
}

/// Automatic per-turn verification policy shown under `Check each turn's changes`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VerifyMode {
    /// Runs `cargo check` / project check automatically after edits.
    #[default]
    Auto,
    /// Runs project checks after every turn.
    Always,
    /// Disables automatic post-turn checks.
    Off,
}

impl VerifyMode {
    /// All modes in menu display order.
    pub const ALL: [Self; 3] = [Self::Auto, Self::Always, Self::Off];

    /// Short label shown in the submenu.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Always => "Always",
            Self::Off => "Off",
        }
    }

    /// Two-line subtitle shown under `Check each turn's changes`.
    #[must_use]
    pub const fn subtitle(self) -> &'static str {
        match self {
            Self::Auto => "Auto: runs cargo check after edits",
            Self::Always => "Always: runs check after every turn",
            Self::Off => "Off: no automatic checks",
        }
    }

    /// Stable string key for persistence.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Always => "always",
            Self::Off => "off",
        }
    }

    /// Parses a persisted string key back into [`VerifyMode`].
    #[must_use]
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "always" => Self::Always,
            "off" => Self::Off,
            _ => Self::Auto,
        }
    }
}

/// Human-readable labels extracted from a raw engine tool summary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormattedStep {
    /// Short action label for the step bar header (`Reading file`, `Running command`).
    pub header_label: String,
    /// Optional monospace target/command shown beside the header label (`Cargo.toml`, `cargo test`).
    pub detail: String,
    /// Single-line label for an entry inside the expanded steps list (`Read Cargo.toml`).
    pub row_label: String,
}

fn strip_workspace_prefix(text: &str, workspace: &str) -> String {
    let ws = workspace.trim_end_matches(['/', '\\']);
    if ws.is_empty() {
        return text.to_owned();
    }
    let with_slash = format!("{ws}/");
    let with_backslash = format!("{ws}\\");
    text.replace(&with_slash, "").replace(&with_backslash, "")
}

/// Formats a raw engine tool summary (e.g. `read_file /abs/path/Cargo.toml` or `Bash git status`)
/// into clean human labels with workspace-relative paths.
#[must_use]
pub fn format_tool_step(summary: &str, workspace: &str, active: bool) -> FormattedStep {
    let raw = summary.lines().next().unwrap_or_default().trim();
    if raw.is_empty() {
        return FormattedStep {
            header_label: if active { "Working".into() } else { "Step".into() },
            detail: String::new(),
            row_label: "Step".into(),
        };
    }
    let (tool, rest) = match raw.split_once(char::is_whitespace) {
        Some((t, r)) => (t.trim(), r.trim()),
        None => (raw, ""),
    };
    let arg = strip_workspace_prefix(rest, workspace);
    let (present, past, verb) = match tool {
        "Bash" | "bash" | "run_command" | "Shell" | "shell" => ("Running command", "Ran command", "Run"),
        "read_file" | "Read" | "view_file" => ("Reading file", "Read file", "Read"),
        "edit_file" | "Edit" | "replace_file_content" | "multi_replace_file_content" => {
            ("Editing file", "Edited file", "Edit")
        }
        "write_file" | "Write" | "write_to_file" => ("Writing file", "Wrote file", "Write"),
        "update_steps" | "TodoWrite" => ("Updating plan", "Updated plan", "Update plan"),
        "Grep" | "grep_search" => ("Searching code", "Searched code", "Search"),
        "Glob" | "find_by_name" => ("Finding files", "Found files", "Find"),
        "search_web" | "WebSearch" => ("Searching web", "Searched web", "Search web"),
        "WebFetch" | "read_url_content" => ("Fetching page", "Fetched page", "Fetch"),
        "manage_task" => ("Checking task", "Checked task", "Task"),
        "invoke_subagent" | "Agent" => ("Running subagent", "Ran subagent", "Subagent"),
        _ => {
            let clean_tool = tool.replace('_', " ");
            let mut chars = clean_tool.chars();
            let titled = match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::from("Step"),
            };
            let row_label = if arg.is_empty() {
                titled.clone()
            } else {
                format!("{titled} {arg}")
            };
            return FormattedStep {
                header_label: titled,
                detail: arg,
                row_label,
            };
        }
    };
    let header_label = if active { present } else { past }.to_owned();
    let row_label = if arg.is_empty() {
        verb.to_owned()
    } else {
        format!("{verb} {arg}")
    };
    FormattedStep {
        header_label,
        detail: arg,
        row_label,
    }
}

/// Classification of a raw engine `state.notes` entry for live Turnout rendering.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LiveNoteKind {
    /// Bookkeeping noise (auto-approvals, duplicate route echo) that should not clutter chat.
    Ignore,
    /// Model failover / retry transition formatted for a switch banner.
    Failover(String),
    /// Genuine user-facing informational note.
    Info(String),
}

/// Condenses raw engine routing reasons (`task: security (0.56) → antigravity model; ...`)
/// into a calm single-line summary.
#[must_use]
pub fn format_routing_note(model: &str, reason: &str) -> String {
    let trimmed = reason.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if let Some((before_arrow, _after_arrow)) = trimmed.split_once('→') {
        let task_part = before_arrow.trim();
        let task = task_part
            .strip_prefix("task:")
            .map(str::trim)
            .unwrap_or(task_part);
        let task_clean = task
            .split_once('(')
            .map_or(task, |(head, _)| head.trim());
        if !model.is_empty() && !task_clean.is_empty() {
            return format!("Routed to {model} for {task_clean}");
        }
        if !model.is_empty() {
            return format!("Routed to {model}");
        }
    }
    trimmed.to_owned()
}

fn strip_provider_prefix(token: &str) -> &str {
    match token.split_once(':') {
        Some((prov, rest))
            if matches!(
                prov.to_ascii_lowercase().as_str(),
                "claude" | "codex" | "gemini" | "antigravity" | "deepseek" | "grok"
            ) && !rest.is_empty() =>
        {
            rest
        }
        _ => token,
    }
}

/// Classifies and formats a raw live engine note for Turnout's conversation stream.
#[must_use]
pub fn classify_live_note(line: &str, active_model: &str) -> LiveNoteKind {
    let trimmed = line.trim();
    if trimmed.is_empty()
        || trimmed.contains("auto-allowed")
        || trimmed.contains("allowed (remembered)")
        || trimmed.starts_with("✓ allowed")
        || trimmed.starts_with("task:")
        || trimmed.contains(" → ")
    {
        return LiveNoteKind::Ignore;
    }

    let is_failover = trimmed.contains("trying the next model")
        || trimmed.contains("trying another model")
        || trimmed.contains("trying another provider");
    if is_failover {
        let without_discarded = trimmed
            .replace(" (output of the failed attempt discarded)", "")
            .replace(" (partial output discarded)", "");
        let cause = without_discarded
            .split(": trying ")
            .next()
            .and_then(|s| s.split("; trying ").next())
            .unwrap_or(&without_discarded)
            .trim();
        let cause = match cause.split_once(char::is_whitespace) {
            Some((first, rest)) => format!("{} {}", strip_provider_prefix(first), rest.trim()),
            None => strip_provider_prefix(cause).to_owned(),
        };
        let msg = if active_model.is_empty() || active_model == "Routing…" {
            format!("{cause} — trying another model.")
        } else {
            format!("{cause} — switched to {active_model}.")
        };
        return LiveNoteKind::Failover(msg);
    }

    LiveNoteKind::Info(trimmed.to_owned())
}

/// Formats the hover tooltip for `Put files back to before this turn`.
#[must_use]
pub fn format_rewind_tooltip(files: &[String]) -> String {
    match files {
        [] => "Puts changed files back to how they were before this turn. The chat stays. Turnout asks before it does it.".into(),
        [only] => format!(
            "Puts {only} back to how it was before this turn. The chat stays. Turnout asks before it does it."
        ),
        [first, second] => format!(
            "Puts {first} and {second} back to how they were before this turn. The chat stays. Turnout asks before it does it."
        ),
        [first, second, rest @ ..] => {
            let n = rest.len();
            let noun = if n == 1 { "file" } else { "files" };
            format!(
                "Puts {first}, {second} and {n} more {noun} back to how they were before this turn. The chat stays. Turnout asks before it does it."
            )
        }
    }
}

/// Formats a Unix timestamp in seconds plus a local UTC offset in seconds as `H:MM AM/PM`.
#[must_use]
pub fn format_clock_12h(unix_secs: u64, utc_offset_secs: i64) -> String {
    let shifted = (unix_secs as i64).saturating_add(utc_offset_secs);
    let secs_in_day = shifted.rem_euclid(86_400) as u64;
    let hour24 = (secs_in_day / 3_600) as u32;
    let minute = ((secs_in_day % 3_600) / 60) as u32;
    let (hour12, suffix) = match hour24 {
        0 => (12, "AM"),
        1..=11 => (hour24, "AM"),
        12 => (12, "PM"),
        _ => (hour24 - 12, "PM"),
    };
    format!("{hour12}:{minute:02} {suffix}")
}

/// Formats a chat transcript as a clean Markdown document for `Save as Markdown`.
#[must_use]
pub fn format_session_markdown(title: &str, entries: &[(bool, &str, &str)]) -> String {
    let heading = if title.trim().is_empty() { "Turnout session" } else { title.trim() };
    let mut out = format!("# {heading}\n");
    for (is_user, author, body) in entries {
        if body.trim().is_empty() {
            continue;
        }
        out.push('\n');
        let label = if *is_user {
            "You"
        } else if author.trim().is_empty() {
            "Assistant"
        } else {
            author.trim()
        };
        out.push_str("## ");
        out.push_str(label);
        out.push_str("\n\n");
        out.push_str(body.trim());
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attachment_kinds_use_mono_for_code_paths_and_logs() {
        assert!(AttachKind::Code.uses_mono_name());
        assert!(AttachKind::Log.uses_mono_name());
        assert!(AttachKind::Mention.uses_mono_name());
        assert!(!AttachKind::Image.uses_mono_name());
        assert!(!AttachKind::Video.uses_mono_name());
    }

    #[test]
    fn default_composer_starts_in_ask_mode_at_sixty_two_percent() {
        let c = ComposerSpec::default();
        assert_eq!(c.mode, "Ask");
        assert_eq!(c.percent, 62);
        assert!(!c.running);
    }

    #[test]
    fn parse_file_uri_list_decodes_spaces_and_rejects_plain_text() {
        let parsed = parse_file_uri_list("# comment\nfile:///tmp/my%20file.png\nfile://localhost/tmp/a.rs\n")
            .expect("valid file URI list");
        assert_eq!(parsed, vec!["/tmp/my file.png", "/tmp/a.rs"]);
        assert_eq!(parse_file_uri_list("file:///C:/Users/me/shot.png"), Some(vec!["C:/Users/me/shot.png".into()]));
        assert_eq!(parse_file_uri_list("hello world"), None);
        assert_eq!(parse_file_uri_list("file:///tmp/a.rs\nnot a uri"), None);
        assert_eq!(parse_file_uri_list("file:///tmp/bad%ZZ.rs"), None);
    }

    #[test]
    fn parse_pasted_paths_handles_plain_quoted_and_escaped_paths() {
        assert_eq!(
            parse_pasted_paths("/Users/me/Desktop/Screenshot 2026-12-15 at 00.00.54.png"),
            Some(vec!["/Users/me/Desktop/Screenshot 2026-12-15 at 00.00.54.png".into()])
        );
        assert_eq!(
            parse_pasted_paths("'/Users/me/Desktop/my shot.png'"),
            Some(vec!["/Users/me/Desktop/my shot.png".into()])
        );
        assert_eq!(
            parse_pasted_paths(r"/Users/me/Desktop/Screenshot\ 2026-12-15\ at\ 00.00.54.png"),
            Some(vec!["/Users/me/Desktop/Screenshot 2026-12-15 at 00.00.54.png".into()])
        );
        assert_eq!(parse_pasted_paths("relative/path.rs"), None);
        assert_eq!(parse_pasted_paths("hello world"), None);
    }

    #[test]
    fn is_long_paste_checks_lines_and_bytes() {
        assert!(!is_long_paste("short text"));
        assert!(!is_long_paste("   \n".repeat(40).as_str()));
        assert!(is_long_paste(&"line\n".repeat(LONG_PASTE_LINES)));
        assert!(is_long_paste(&"x".repeat(LONG_PASTE_BYTES)));
    }

    #[test]
    fn attach_kind_and_size_match_file_types() {
        assert_eq!(attach_kind_for_name("src", false, false, true), AttachKind::Folder);
        assert_eq!(attach_kind_for_name("Pasted text", false, true, false), AttachKind::Paste);
        assert_eq!(attach_kind_for_name("shot.png", true, false, false), AttachKind::Image);
        assert_eq!(attach_kind_for_name("spec.pdf", false, false, false), AttachKind::Doc);
        assert_eq!(attach_kind_for_name("main.rs", false, false, false), AttachKind::Code);
        assert_eq!(attach_kind_for_name("build.log", false, false, false), AttachKind::Log);
        assert_eq!(attach_kind_for_name("demo.mp4", false, false, false), AttachKind::Video);
        assert_eq!(format_attachment_size(840), "840 B");
        assert_eq!(format_attachment_size(18_400), "18 KB");
        assert_eq!(format_attachment_size(1_200_000), "1.2 MB");
    }

    #[test]
    fn verify_mode_roundtrips_and_formats_subtitles() {
        for mode in VerifyMode::ALL {
            assert_eq!(VerifyMode::parse(mode.as_str()), mode);
            assert!(mode.subtitle().starts_with(mode.label()));
        }
        assert_eq!(VerifyMode::parse("unknown"), VerifyMode::Auto);
    }

    #[test]
    fn rewind_tooltip_matches_design_copy_for_file_counts() {
        assert_eq!(
            format_rewind_tooltip(&["src/parser.rs".into(), "tests/empty.rs".into()]),
            "Puts src/parser.rs and tests/empty.rs back to how they were before this turn. The chat stays. Turnout asks before it does it."
        );
        assert_eq!(
            format_rewind_tooltip(&["src/parser.rs".into()]),
            "Puts src/parser.rs back to how it was before this turn. The chat stays. Turnout asks before it does it."
        );
        assert_eq!(
            format_rewind_tooltip(&["a.rs".into(), "b.rs".into(), "c.rs".into(), "d.rs".into()]),
            "Puts a.rs, b.rs and 2 more files back to how they were before this turn. The chat stays. Turnout asks before it does it."
        );
    }

    #[test]
    fn clock_12h_formats_am_pm_and_midnight() {
        assert_eq!(format_clock_12h(0, 0), "12:00 AM");
        assert_eq!(format_clock_12h(12 * 3600 + 5 * 60, 0), "12:05 PM");
        assert_eq!(format_clock_12h(16 * 3600 + 33 * 60, 0), "4:33 PM");
        assert_eq!(format_clock_12h(16 * 3600 + 33 * 60, 3600), "5:33 PM");
    }

    #[test]
    fn session_markdown_formats_heading_and_turns() {
        let md = format_session_markdown(
            "Empty input error",
            &[(true, "You", "Fix empty input"), (false, "Codex", "Done.")],
        );
        assert!(md.starts_with("# Empty input error\n"));
        assert!(md.contains("## You\n\nFix empty input\n"));
        assert!(md.contains("## Codex\n\nDone.\n"));
    }

    #[test]
    fn format_tool_step_humanizes_names_and_strips_workspace_prefix() {
        let ws = "/Users/jitera/Playground/jev-switch";
        let read = format_tool_step("read_file /Users/jitera/Playground/jev-switch/Cargo.toml", ws, false);
        assert_eq!(read.header_label, "Read file");
        assert_eq!(read.detail, "Cargo.toml");
        assert_eq!(read.row_label, "Read Cargo.toml");

        let bash = format_tool_step("Bash git show --stat e0593a31", ws, true);
        assert_eq!(bash.header_label, "Running command");
        assert_eq!(bash.detail, "git show --stat e0593a31");
        assert_eq!(bash.row_label, "Run git show --stat e0593a31");

        let plan = format_tool_step("update_steps", ws, false);
        assert_eq!(plan.header_label, "Updated plan");
        assert!(plan.detail.is_empty());
        assert_eq!(plan.row_label, "Update plan");
    }

    #[test]
    fn routing_and_live_note_formatters_drop_noise_and_clean_failover() {
        assert_eq!(
            format_routing_note(
                "gemini-4-neon-high",
                "task: security (0.56) → antigravity gemini-4-neon-high; first turn; best measured for security: Coding Agent Index 59"
            ),
            "Routed to gemini-4-neon-high for security"
        );
        assert_eq!(
            classify_live_note("✓ allowed (remembered) ls -la crates/", "gemini-4-neon-high"),
            LiveNoteKind::Ignore
        );
        assert_eq!(
            classify_live_note("task: security (0.56) → antigravity gemini-4-neon-high", "gemini-4-neon-high"),
            LiveNoteKind::Ignore
        );
        assert_eq!(
            classify_live_note(
                "antigravity:claude-opus-5-5-high hit its limit (resets 1h13m48s): trying the next model (output of the failed attempt discarded)",
                "gemini-4-neon-high"
            ),
            LiveNoteKind::Failover(
                "claude-opus-5-5-high hit its limit (resets 1h13m48s) — switched to gemini-4-neon-high.".into()
            )
        );
    }
}
