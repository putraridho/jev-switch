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
}
