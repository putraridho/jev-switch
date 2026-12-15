//! Live `jev-chat-core` transcript adapter and exact design fixtures for Turnout's conversation screens.

use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

use jev_chat_core::ipc::{
    ChatAttachment, ChatAttachmentKind, ChatMessage, ChatMode, ChatPermissionPrompt, ChatPin, ChatQueuedMessage,
    ChatRole, ChatSessionState, ChatTurnStatus,
};
use jev_usage_core::ipc::ProviderKey;
use turnout_kit::{ButtonVariant, IconName, ProviderMark, Status};

use crate::domain::markdown::{parse_markdown, parse_streaming_markdown};
use crate::domain::{
    attach_kind_for_name, classify_live_note, format_attachment_size, format_clock_12h, format_rewind_tooltip,
    format_routing_note, format_tool_step, ActionChipSpec, AttachKind, AttachmentPillSpec,
    AttachmentPreviewModel, AttemptRowSpec, ButtonSpec, CenterColumnModel, ChoiceSpec, CommandMenuEntry,
    CommandMenuModel, ComposerAttachment, ComposerSpec, ComposerTop, ConversationItem, DetailRowSpec,
    DetailSectionSpec, FailCardSpec, FileChipSpec, InlineSpan, LiveNoteKind, LogBlockSpec, LogLineSpec, LogStatus,
    MediaKind, PreviewThumbSpec, QueuedItemSpec, SentItem, SessionBarSpec, StepBarSpec, StepListEntry, StepState,
    SwitchDetailsSpec, TermLineSpec, TermTone, TurnActionsSpec, TurnBlock, TurnHeaderKind, WorkerRowSpec,
    WorkersPanelSpec,
};

fn parser_file_chips() -> Vec<FileChipSpec> {
    vec![
        FileChipSpec { path: "src/parser.rs".into(), add: 4, del: 1 },
        FileChipSpec { path: "tests/empty.rs".into(), add: 17, del: 0 },
    ]
}

fn recovery_buttons() -> Vec<ButtonSpec> {
    vec![
        ButtonSpec { label: "Fix the 2 tests".into(), variant: ButtonVariant::Primary },
        ButtonSpec { label: "Keep old behaviour".into(), variant: ButtonVariant::Secondary },
        ButtonSpec { label: "Undo my changes".into(), variant: ButtonVariant::Ghost },
    ]
}

fn failed_step_log() -> LogBlockSpec {
    LogBlockSpec {
        title: "cargo test -p parser · 39 passed · 2 failed".into(),
        failed: true,
        lines: vec![
            LogLineSpec { status: LogStatus::Fail, text: "parser::tests::empty_returns_empty_list".into() },
            LogLineSpec { status: LogStatus::Fail, text: "parser::tests::roundtrip_empty".into() },
            LogLineSpec { status: LogStatus::Note, text: "expected Ok([]), got Err(EmptyInput)".into() },
        ],
    }
}

fn running_step_log(last_more: &str) -> LogBlockSpec {
    LogBlockSpec {
        title: String::new(),
        failed: false,
        lines: vec![
            LogLineSpec { status: LogStatus::Ok, text: "parser::tests::trims_whitespace".into() },
            LogLineSpec { status: LogStatus::Ok, text: "parser::tests::empty_input".into() },
            LogLineSpec { status: LogStatus::Ok, text: "parser::tests::spaces_only_input".into() },
            LogLineSpec { status: LogStatus::More, text: last_more.into() },
        ],
    }
}

fn failed_step_prose() -> Vec<InlineSpan> {
    vec![
        InlineSpan::Text("The new empty-input tests pass, but 2 older tests now fail. They expected ".into()),
        InlineSpan::Code("parse(\"\")".into()),
        InlineSpan::Text(" to return an empty list, so my change broke them. I stopped here so nothing else runs on top of a broken build.".into()),
    ]
}

fn running_prose() -> Vec<InlineSpan> {
    vec![
        InlineSpan::Text("Blank and spaces-only input now return ".into()),
        InlineSpan::Code("ParseError::EmptyInput".into()),
        InlineSpan::Text(" instead of panicking. I added two tests for it and I'm running the parser's tests now".into()),
    ]
}

/// Screen `1.2 · Session open in the terminal too`.
pub fn shared_terminal_center() -> CenterColumnModel {
    CenterColumnModel {
        items: vec![
            ConversationItem::Heading { title: "Empty input error".into(), started: "Started 4:31 PM".into(), menu_open: None },
            ConversationItem::RoutingNote { mark: ProviderMark::Codex, text: "Routed to Codex because Claude is past 80% of its limit.".into() },
            ConversationItem::UserMessage("Blank input should give a clear error, not a panic. Add tests for it.".into()),
            ConversationItem::Turn(vec![
                TurnBlock::Header(TurnHeaderKind::Model { mark: ProviderMark::Codex, name: "Codex".into(), time: "1:12".into(), state: Some(Status::Working) }),
                TurnBlock::StepBar(StepBarSpec { step: 5, total: 5, label: "Handle other kinds of spaces".into(), state: Status::Working, detail: String::new(), open: false, items: Vec::new() }),
                TurnBlock::TerminalEvent {
                    text: "You allowed".into(),
                    command: "cargo test -p parser".into(),
                    after: "in the terminal".into(),
                    result: "14 passed".into(),
                    time: "6:47 PM".into(),
                },
            ]),
            ConversationItem::FromTerminal { time: "6:52 PM".into() },
            ConversationItem::UserMessage("Also treat non-breaking spaces and tabs as empty.".into()),
            ConversationItem::WorkingLine { text: "Codex is changing".into(), code: "src/parser.rs".into() },
            ConversationItem::InfoNote {
                icon: IconName::Layers,
                title: "One session, two places".into(),
                text: "Messages, approvals and questions show in both. Whichever you answer first counts.".into(),
            },
        ],
        workers: None,
        composer: ComposerSpec {
            placeholder: "Message Codex. It also shows in the terminal.".into(),
            running: true,
            percent: 26,
            ..ComposerSpec::default()
        },
        session_bar: None,
    }
}

/// Screen `3.3 · AI working on its turn` (`steps_open = true`) and `1.3 · Both panels folded` (`steps_open = false`).
pub fn working_center(steps_open: bool, routing_text: &str, placeholder: &str) -> CenterColumnModel {
    let items = if steps_open {
        vec![
            StepListEntry::Summary { text: "45 steps done".into(), done: true },
            StepListEntry::Row { n: 46, label: "Add tests for blank input".into(), state: StepState::Done, time: String::new() },
            StepListEntry::Row { n: 47, label: "Run the tests".into(), state: StepState::Current, time: "0:42".into() },
            StepListEntry::Row { n: 48, label: "Update the error docs".into(), state: StepState::Next, time: String::new() },
            StepListEntry::Row { n: 49, label: "Check the lexer for the same bug".into(), state: StepState::Next, time: String::new() },
            StepListEntry::Summary { text: "71 more steps".into(), done: false },
        ]
    } else {
        Vec::new()
    };
    CenterColumnModel {
        items: vec![
            ConversationItem::Heading { title: "Empty input error".into(), started: "Started 4:31 PM".into(), menu_open: None },
            ConversationItem::RoutingNote { mark: ProviderMark::Codex, text: routing_text.into() },
            ConversationItem::UserMessage("Blank input should give a clear error, not a panic. Add tests for it.".into()),
            ConversationItem::Turn(vec![
                TurnBlock::Header(TurnHeaderKind::Model { mark: ProviderMark::Codex, name: "Codex".into(), time: "0:42".into(), state: Some(Status::Working) }),
                TurnBlock::StepBar(StepBarSpec {
                    step: 47,
                    total: 120,
                    label: "Running the tests".into(),
                    state: Status::Working,
                    detail: "cargo test -p parser".into(),
                    open: steps_open,
                    items,
                }),
                TurnBlock::Prose { spans: running_prose(), streaming: true },
                TurnBlock::Log(running_step_log("running 38 more")),
                TurnBlock::Files(parser_file_chips()),
            ]),
        ],
        workers: None,
        composer: ComposerSpec { placeholder: placeholder.into(), running: true, ..ComposerSpec::default() },
        session_bar: None,
    }
}

/// Screen `1.4 · Narrow window · 720`.
pub fn narrow_center() -> CenterColumnModel {
    CenterColumnModel {
        items: vec![
            ConversationItem::Heading { title: "Empty input error".into(), started: String::new(), menu_open: None },
            ConversationItem::RoutingNote { mark: ProviderMark::Codex, text: "Codex · Claude is past 80%".into() },
            ConversationItem::UserMessage("Blank input should give a clear error, not a panic. Add tests for it.".into()),
            ConversationItem::Turn(vec![
                TurnBlock::Header(TurnHeaderKind::Model { mark: ProviderMark::Codex, name: "Codex".into(), time: "01:12".into(), state: Some(Status::Needs) }),
                TurnBlock::StepBar(StepBarSpec { step: 4, total: 5, label: "Run the tests".into(), state: Status::Needs, detail: String::new(), open: false, items: Vec::new() }),
                TurnBlock::Prose {
                    spans: vec![
                        InlineSpan::Text("Blank and spaces-only input now returns ".into()),
                        InlineSpan::Code("ParseError::EmptyInput".into()),
                        InlineSpan::Text(". I'd like to run the parser's tests.".into()),
                    ],
                    streaming: false,
                },
                TurnBlock::Files(parser_file_chips()),
            ]),
        ],
        workers: None,
        composer: ComposerSpec {
            placeholder: "Or tell Codex what to do instead…".into(),
            top: ComposerTop::ApprovalCard {
                who: "Codex".into(),
                command: "cargo test -p parser".into(),
                note: "Reads and builds only. Changes no files.".into(),
                allow: "Allow once".into(),
                always: "Always allow here".into(),
                deny: "No…".into(),
            },
            ..ComposerSpec::default()
        },
        session_bar: None,
    }
}

/// Base failed-step conversation shared by `2.1`, `2.2`, `2.3`, `5.3`, and `6.2`.
pub fn failed_step_center(
    routing_text: &str,
    composer: ComposerSpec,
    session_bar: bool,
    session_menu_open: Option<bool>,
    turn_actions: Option<TurnActionsSpec>,
) -> CenterColumnModel {
    let mut blocks = vec![
        TurnBlock::Header(TurnHeaderKind::Model { mark: ProviderMark::Codex, name: "Codex".into(), time: "1:58".into(), state: Some(Status::Failed) }),
        TurnBlock::StepBar(StepBarSpec { step: 47, total: 120, label: "Run the tests".into(), state: Status::Failed, detail: String::new(), open: false, items: Vec::new() }),
        TurnBlock::Prose { spans: failed_step_prose(), streaming: false },
        TurnBlock::Log(failed_step_log()),
        TurnBlock::ReplyActions { dimmed: false, buttons: recovery_buttons() },
        TurnBlock::Files(parser_file_chips()),
    ];
    if let Some(actions) = turn_actions {
        blocks.push(TurnBlock::TurnActions(actions));
    }
    CenterColumnModel {
        items: vec![
            ConversationItem::Heading { title: "Empty input error".into(), started: "Started 4:31 PM".into(), menu_open: session_menu_open },
            ConversationItem::RoutingNote { mark: ProviderMark::Codex, text: routing_text.into() },
            ConversationItem::UserMessage("Blank input should give a clear error, not a panic. Add tests for it.".into()),
            ConversationItem::Turn(blocks),
        ],
        workers: None,
        composer,
        session_bar: session_bar.then(|| SessionBarSpec { effort: "High".into(), orchestrate: true }),
    }
}

/// Screen `2.1 · Command menu` center + floating command menu model.
pub fn command_menu_fixture() -> (CenterColumnModel, CommandMenuModel) {
    let center = failed_step_center(
        "Codex is handling this. Claude is over your 80% limit.",
        ComposerSpec { text: "/".into(), ..ComposerSpec::default() },
        true,
        None,
        None,
    );
    let cmd = |label: &str, hint: &str, command: &str, active: bool| CommandMenuEntry::Command {
        label: label.into(),
        hint: hint.into(),
        command: command.into(),
        active,
    };
    let menu = CommandMenuModel {
        width: 520.0,
        height: 600.0,
        title: "Commands".into(),
        hint: "Type to filter".into(),
        keys: "↑↓ Enter Esc".into(),
        footer: "Scroll for more: skills, recipes, workers, MCP, spend".into(),
        footer_label: "Also opens with".into(),
        footer_keys: "⌘K".into(),
        entries: vec![
            CommandMenuEntry::Group("This chat".into()),
            cmd("Compact the chat", "Summarize older turns to make room", "/compact", true),
            cmd("How full the chat is", "", "/context", false),
            cmd("Put files back to an earlier turn", "", "/rewind", false),
            cmd("Copy the last answer", "", "/copy", false),
            cmd("Save the chat as Markdown", "", "/export", false),
            cmd("Rename this session", "", "/rename", false),
            CommandMenuEntry::Group("Model".into()),
            cmd("Pin a model", "", "/model", false),
            cmd("How hard it thinks", "", "/effort", false),
            cmd("Orchestrate", "", "/orchestrate", false),
            cmd("Let Codex work for hours", "", "/persistent", false),
            cmd("Show the model's reasoning", "", "/thinking", false),
            cmd("Check each turn's changes", "", "/verify", false),
            cmd("Why this model", "", "/why", false),
            CommandMenuEntry::Group("Changes".into()),
            cmd("Review what changed", "", "/diff", false),
            cmd("Undo the last turn", "", "/undo", false),
            cmd("Review for bugs", "", "/review", false),
            cmd("Commit", "", "/commit", false),
            cmd("Prepare a pull request", "", "/pr", false),
            CommandMenuEntry::Group("Project".into()),
            cmd("Write AGENTS.md", "", "/init", false),
            cmd("Project instructions", "", "/memory", false),
        ],
    };
    (center, menu)
}

/// Screen `2.3 · Attachments in the message box`.
pub fn attachments_center() -> CenterColumnModel {
    failed_step_center(
        "Codex is handling this. Claude is over your 80% limit.",
        ComposerSpec {
            text: "This is what I get when I run it. The log has the full output, and the lexer might have the same bug.".into(),
            top: ComposerTop::Attachments(vec![
                ComposerAttachment { kind: AttachKind::Image, name: "Screenshot 4.38 PM".into(), meta: "Image · 214 KB".into(), progress: 100, path: None },
                ComposerAttachment { kind: AttachKind::Log, name: "test-run.log".into(), meta: "Sent as a path · 2.1 KB".into(), progress: 100, path: None },
                ComposerAttachment { kind: AttachKind::Mention, name: "src/lexer.rs".into(), meta: "File in this folder".into(), progress: 100, path: None },
            ]),
            ..ComposerSpec::default()
        },
        false,
        None,
        None,
    )
}

/// Screen `3.1 · Sent with attachments` (and underlying background of `3.2 · Attachment preview`).
pub fn sent_attachments_center() -> CenterColumnModel {
    CenterColumnModel {
        items: vec![
            ConversationItem::Turn(vec![
                TurnBlock::Prose { spans: failed_step_prose(), streaming: false },
                TurnBlock::Log(failed_step_log()),
                TurnBlock::ReplyActions { dimmed: true, buttons: recovery_buttons() },
                TurnBlock::Files(parser_file_chips()),
            ]),
            ConversationItem::SentMessage {
                rows: vec![vec![
                    SentItem::MediaTile { kind: MediaKind::Image, width: 176.0, height: 110.0, duration: String::new(), path: None },
                    SentItem::Pill {
                        kind: AttachKind::Log,
                        name: "parser-test-run…output.log".into(),
                        meta: "2.1 KB".into(),
                        full: "parser-test-run-2026-12-13-full-output.log".into(),
                        hovered: true,
                    },
                    SentItem::Pill { kind: AttachKind::Mention, name: "src/lexer.rs".into(), meta: String::new(), full: String::new(), hovered: false },
                ]],
                text: "This is what I get when I run it. The log has the full output, and the lexer might have the same bug.".into(),
                meta: "4:38 PM".into(),
            },
            ConversationItem::Turn(vec![
                TurnBlock::Header(TurnHeaderKind::Model { mark: ProviderMark::Codex, name: "Codex".into(), time: "0:06".into(), state: Some(Status::Working) }),
                TurnBlock::Prose {
                    spans: vec![
                        InlineSpan::Text("Your screenshot shows the same panic as line 42 of the log. Checking ".into()),
                        InlineSpan::Code("src/lexer.rs".into()),
                        InlineSpan::Text(" for it now".into()),
                    ],
                    streaming: true,
                },
            ]),
        ],
        workers: None,
        composer: ComposerSpec {
            placeholder: "Queue a message for when Codex finishes this turn…".into(),
            running: true,
            ..ComposerSpec::default()
        },
        session_bar: None,
    }
}

/// Full-window lightbox model for screen `3.2 · Attachment preview`.
pub fn attachment_preview_fixture() -> AttachmentPreviewModel {
    let line = |text: &str, tone: TermTone, cursor: bool| TermLineSpec { text: text.into(), tone, cursor };
    AttachmentPreviewModel {
        width: 1438.0,
        height: 854.0,
        kind: AttachKind::Image,
        name: "Screenshot 4.38 PM.png".into(),
        meta: "214 KB · 1 of 3 · sent to Codex at 4:38 PM".into(),
        has_prev: false,
        has_next: true,
        shot_width: 860.0,
        shot_height: 400.0,
        lines: vec![
            line("~/proj/parser on main", TermTone::Dim, false),
            line("$ cargo run -- ''", TermTone::Plain, false),
            line(" Compiling parser v0.4.2 (~/proj/parser)", TermTone::Dim, false),
            line(" Finished dev profile in 1.84s", TermTone::Dim, false),
            line(" Running target/debug/parser ''", TermTone::Dim, false),
            line("thread 'main' panicked at src/parser.rs:42:9:", TermTone::Failed, false),
            line("index out of bounds: the len is 0 but the index is 0", TermTone::Failed, false),
            line("note: run with RUST_BACKTRACE=1 to display a backtrace", TermTone::Faint, false),
            line("$ ", TermTone::Plain, true),
        ],
        thumbs: vec![
            PreviewThumbSpec { kind: AttachKind::Image, label: String::new(), selected: true },
            PreviewThumbSpec { kind: AttachKind::Log, label: ".log".into(), selected: false },
            PreviewThumbSpec { kind: AttachKind::Mention, label: "lexer.rs".into(), selected: false },
        ],
    }
}

/// Screen `3.4 · Messages queued while it works`.
pub fn queued_center() -> CenterColumnModel {
    let mut center = working_center(false, "Codex is handling this. Claude is over your 80% limit.", "");
    center.composer = ComposerSpec {
        text: "And check whether the lexer has the same problem".into(),
        running: true,
        top: ComposerTop::Queue {
            who: "Codex".into(),
            count: 2,
            items: vec![
                QueuedItemSpec { n: 1, text: "Make the error say which line was blank, not just \"empty input\"".into(), active: true },
                QueuedItemSpec { n: 2, text: "Then update the example in the README".into(), active: false },
            ],
        },
        ..ComposerSpec::default()
    };
    center
}

/// Screen `3.5 · Orchestrating helpers`.
pub fn orchestrating_center() -> CenterColumnModel {
    CenterColumnModel {
        items: vec![
            ConversationItem::Heading { title: "Blank input, everywhere".into(), started: "Started 4:52 PM".into(), menu_open: None },
            ConversationItem::RoutingNote { mark: ProviderMark::Claude, text: "Claude Opus is planning and checking. Cheaper models do the parts.".into() },
            ConversationItem::UserMessage("Give blank input a clear error in the lexer, the parser and the CLI, with tests for each.".into()),
            ConversationItem::Turn(vec![
                TurnBlock::Header(TurnHeaderKind::Lead {
                    name: "Claude Opus".into(),
                    role: "plans and checks".into(),
                    time: "3:12".into(),
                    label: "Orchestrating".into(),
                    note: "Split into parts because the request has separate pieces of work. Team score 0.78, the line is 0.60.".into(),
                }),
                TurnBlock::Prose {
                    spans: vec![InlineSpan::Text(
                        "The lexer part is in and its tests pass. I'm waiting on the parser and the CLI, then I'll read both changes and run all the tests before I report.".into(),
                    )],
                    streaming: false,
                },
            ]),
        ],
        workers: Some(WorkersPanelSpec {
            label: "Workers".into(),
            summary: "1 done · 2 running · 1 replaced".into(),
            note: "Work merges on its own when the tests pass".into(),
            rows: vec![
                WorkerRowSpec { part: "Lexer".into(), model: "Codex".into(), provider: Some(ProviderMark::Codex), status: Status::Done, text: "Tests passed, merged into your files".into(), add: 18, del: 2, time: "1:40".into() },
                WorkerRowSpec { part: "Parser".into(), model: "DeepSeek".into(), provider: None, status: Status::Working, text: "Running cargo test -p parser".into(), add: 0, del: 0, time: "2:05".into() },
                WorkerRowSpec { part: "CLI".into(), model: "Grok".into(), provider: None, status: Status::Failed, text: "This Grok model isn't on your plan".into(), add: 0, del: 0, time: "0:08".into() },
                WorkerRowSpec { part: "CLI".into(), model: "Antigravity".into(), provider: None, status: Status::Working, text: "Took over from Grok · editing src/main.rs".into(), add: 0, del: 0, time: "0:51".into() },
            ],
        }),
        composer: ComposerSpec {
            placeholder: "Queue a message for when the team finishes…".into(),
            provider: ProviderMark::Auto,
            model: "Auto".into(),
            running: true,
            ..ComposerSpec::default()
        },
        session_bar: Some(SessionBarSpec { effort: "High".into(), orchestrate: true }),
    }
}

/// Screen `4.1 · Approve a command`.
pub fn approve_command_center() -> CenterColumnModel {
    CenterColumnModel {
        items: vec![
            ConversationItem::Heading { title: "Empty input error".into(), started: "Started 4:31 PM".into(), menu_open: None },
            ConversationItem::RoutingNote { mark: ProviderMark::Codex, text: "Routed to Codex because Claude is past 80% of its limit.".into() },
            ConversationItem::UserMessage("Blank input should give a clear error, not a panic. Add tests for it.".into()),
            ConversationItem::Turn(vec![
                TurnBlock::Header(TurnHeaderKind::Model { mark: ProviderMark::Codex, name: "Codex".into(), time: "1:12".into(), state: Some(Status::Needs) }),
                TurnBlock::StepBar(StepBarSpec { step: 4, total: 5, label: "Run the tests".into(), state: Status::Needs, detail: String::new(), open: false, items: Vec::new() }),
                TurnBlock::Prose {
                    spans: vec![
                        InlineSpan::Text("Blank and spaces-only input now return ".into()),
                        InlineSpan::Code("ParseError::EmptyInput".into()),
                        InlineSpan::Text(" instead of panicking. I added two tests for it. I'd like to run the parser's tests to check nothing else broke.".into()),
                    ],
                    streaming: false,
                },
                TurnBlock::Files(parser_file_chips()),
            ]),
        ],
        workers: None,
        composer: ComposerSpec {
            placeholder: "Or tell Codex what to do instead…".into(),
            approval: Some(("Codex".into(), "cargo test -p parser".into())),
            top: ComposerTop::ApprovalDetail {
                command: "cargo test -p parser".into(),
                where_note: "in ~/proj/parser · reads and builds only, changes no files".into(),
                why: "Why: to check the EmptyInput change didn't break the other parser tests.".into(),
                always: "Always allow cargo test here".into(),
                note: "Also waiting in the terminal · first answer counts".into(),
            },
            ..ComposerSpec::default()
        },
        session_bar: None,
    }
}

/// Screen `4.2 · AI asks a question`.
pub fn ai_question_center() -> CenterColumnModel {
    CenterColumnModel {
        items: vec![
            ConversationItem::Heading { title: "Empty input error".into(), started: "Started 4:31 PM".into(), menu_open: None },
            ConversationItem::RoutingNote { mark: ProviderMark::Codex, text: "Routed to Codex because Claude is past 80% of its limit.".into() },
            ConversationItem::UserMessage("Blank input should give a clear error, not a panic. Add tests for it.".into()),
            ConversationItem::Turn(vec![
                TurnBlock::Header(TurnHeaderKind::Model { mark: ProviderMark::Codex, name: "Codex".into(), time: "1:12".into(), state: Some(Status::Needs) }),
                TurnBlock::StepBar(StepBarSpec { step: 3, total: 5, label: "Add tests".into(), state: Status::Needs, detail: String::new(), open: false, items: Vec::new() }),
                TurnBlock::Prose {
                    spans: vec![
                        InlineSpan::Text("Blank input now returns ".into()),
                        InlineSpan::Code("ParseError::EmptyInput".into()),
                        InlineSpan::Text(". Before I write the tests, I want to check what you count as empty, so the tests match what you mean.".into()),
                    ],
                    streaming: false,
                },
            ]),
        ],
        workers: None,
        composer: ComposerSpec {
            placeholder: "Or reply in your own words…".into(),
            top: ComposerTop::QuestionCard {
                who: "Codex".into(),
                question: "Which inputs should count as empty?".into(),
                hint: "Pick any".into(),
                step: 1,
                total: 2,
                note: "Also asked in the terminal · first answer counts · never answered for you".into(),
                choices: vec![
                    ChoiceSpec { label: "Nothing at all".into(), checked: true, hint: String::new(), other: false },
                    ChoiceSpec { label: "Only spaces and tabs".into(), checked: true, hint: "Recommended".into(), other: false },
                    ChoiceSpec { label: "Only blank lines".into(), checked: false, hint: String::new(), other: false },
                    ChoiceSpec { label: "Something else, type it…".into(), checked: false, hint: String::new(), other: true },
                ],
            },
            ..ComposerSpec::default()
        },
        session_bar: None,
    }
}

/// Screens `5.1 · Model switched mid-turn` (`details_open = false`) and `5.2 · Model switch, details open` (`details_open = true`).
pub fn model_switched_center(details_open: bool) -> CenterColumnModel {
    let mut blocks = vec![
        TurnBlock::Header(TurnHeaderKind::Model { mark: ProviderMark::Codex, name: "Codex".into(), time: "1:06".into(), state: Some(Status::Working) }),
        TurnBlock::StepBar(StepBarSpec { step: 47, total: 120, label: "Run the tests".into(), state: Status::Working, detail: "running again".into(), open: false, items: Vec::new() }),
        TurnBlock::Prose {
            spans: vec![
                InlineSpan::Text("Blank and spaces-only input now return ".into()),
                InlineSpan::Code("ParseError::EmptyInput".into()),
                InlineSpan::Text(" instead of panicking. I added two tests for it and started running the parser's tests.".into()),
            ],
            streaming: false,
        },
    ];
    if !details_open {
        blocks.push(TurnBlock::Log(running_step_log("stopped with 38 still to run")));
    }
    blocks.push(TurnBlock::SwitchNote {
        text: "Codex hit a server error twice. DeepSeek took over at step 47 with everything Codex did so far.".into(),
        open: details_open,
    });
    if details_open {
        blocks.push(TurnBlock::SwitchDetails(SwitchDetailsSpec {
            footer: "When a model fails, Turnout tries every other model, paid ones included.".into(),
            action: "Change".into(),
            sections: vec![
                DetailSectionSpec {
                    title: "What happened".into(),
                    rows: vec![
                        DetailRowSpec { time: "0:38".into(), name: "Codex".into(), text: "Server error".into(), code: "503 Service Unavailable".into(), action: String::new() },
                        DetailRowSpec { time: "0:42".into(), name: "Codex".into(), text: "Server error".into(), code: "connection reset".into(), action: String::new() },
                        DetailRowSpec { time: "0:42".into(), name: "DeepSeek".into(), text: "Took over. Codex sits out the rest of this turn after two errors.".into(), code: String::new(), action: String::new() },
                    ],
                },
                DetailSectionSpec {
                    title: "Why DeepSeek".into(),
                    rows: vec![
                        DetailRowSpec { time: String::new(), name: "Claude".into(), text: "past your 80% line, so it's last in line".into(), code: String::new(), action: String::new() },
                        DetailRowSpec { time: String::new(), name: "Antigravity".into(), text: "login expired".into(), code: String::new(), action: "Log in".into() },
                        DetailRowSpec { time: String::new(), name: "DeepSeek".into(), text: "next free model that can debug. Pay as you go, $18.40 left".into(), code: String::new(), action: String::new() },
                    ],
                },
                DetailSectionSpec {
                    title: "What DeepSeek picked up".into(),
                    rows: vec![DetailRowSpec {
                        time: String::new(),
                        name: String::new(),
                        text: "Codex's reply so far, the 2 files it changed, and the command it was running:".into(),
                        code: "cargo test -p parser".into(),
                        action: String::new(),
                    }],
                },
            ],
        }));
    }
    blocks.push(TurnBlock::Header(TurnHeaderKind::Model { mark: ProviderMark::DeepSeek, name: "DeepSeek".into(), time: "0:24".into(), state: None }));
    blocks.push(TurnBlock::Prose {
        spans: vec![InlineSpan::Text("Codex's test run didn't finish, so I'm running the parser's tests again from the start.".into())],
        streaming: true,
    });
    if !details_open {
        blocks.push(TurnBlock::Log(LogBlockSpec {
            title: String::new(),
            failed: false,
            lines: vec![
                LogLineSpec { status: LogStatus::Ok, text: "parser::tests::trims_whitespace".into() },
                LogLineSpec { status: LogStatus::Ok, text: "parser::tests::empty_input".into() },
                LogLineSpec { status: LogStatus::More, text: "running 39 more".into() },
            ],
        }));
        blocks.push(TurnBlock::Files(parser_file_chips()));
    }
    CenterColumnModel {
        items: vec![
            ConversationItem::Heading { title: "Empty input error".into(), started: "Started 4:31 PM".into(), menu_open: None },
            ConversationItem::RoutingNote { mark: ProviderMark::DeepSeek, text: "Routed to DeepSeek because Codex's servers errored. It's pay as you go.".into() },
            ConversationItem::UserMessage("Blank input should give a clear error, not a panic. Add tests for it.".into()),
            ConversationItem::Turn(blocks),
        ],
        workers: None,
        composer: ComposerSpec {
            placeholder: "Queue a message for when DeepSeek finishes this turn…".into(),
            provider: ProviderMark::Auto,
            model: "DeepSeek".into(),
            running: true,
            ..ComposerSpec::default()
        },
        session_bar: None,
    }
}

/// Screen `5.4 · No model could finish`.
pub fn no_model_finished_center() -> CenterColumnModel {
    CenterColumnModel {
        items: vec![
            ConversationItem::Heading { title: "Empty input error".into(), started: "Started 4:31 PM".into(), menu_open: None },
            ConversationItem::RoutingNote { mark: ProviderMark::Codex, text: "Routed to Codex because Claude is past 80% of its limit.".into() },
            ConversationItem::UserMessage("Blank input should give a clear error, not a panic. Add tests for it.".into()),
            ConversationItem::Turn(vec![
                TurnBlock::Header(TurnHeaderKind::Model { mark: ProviderMark::Codex, name: "Codex".into(), time: "0:42".into(), state: Some(Status::Failed) }),
                TurnBlock::StepBar(StepBarSpec { step: 47, total: 120, label: "Run the tests".into(), state: Status::Failed, detail: String::new(), open: false, items: Vec::new() }),
                TurnBlock::Prose {
                    spans: vec![
                        InlineSpan::Text("Blank and spaces-only input now return ".into()),
                        InlineSpan::Code("ParseError::EmptyInput".into()),
                        InlineSpan::Text(" instead of panicking. I added two tests for it and started running the parser's tests.".into()),
                    ],
                    streaming: false,
                },
                TurnBlock::Log(running_step_log("stopped with 38 still to run")),
                TurnBlock::FailCard(FailCardSpec {
                    title: "No model could finish this turn".into(),
                    text: "Every AI that could take this turn failed. Your changes so far are saved, and the tests didn't finish.".into(),
                    attempts: vec![
                        AttemptRowSpec { name: "Codex".into(), reason: "server error, twice".into(), skipped: false },
                        AttemptRowSpec { name: "DeepSeek".into(), reason: "network error".into(), skipped: false },
                        AttemptRowSpec { name: "Claude".into(), reason: "hit its limit, resets in 2h".into(), skipped: false },
                        AttemptRowSpec { name: "Antigravity".into(), reason: "skipped, login expired".into(), skipped: true },
                    ],
                    actions: vec![
                        ButtonSpec { label: "Try again".into(), variant: ButtonVariant::Primary },
                        ButtonSpec { label: "Check providers".into(), variant: ButtonVariant::Secondary },
                        ButtonSpec { label: "Undo this turn".into(), variant: ButtonVariant::Ghost },
                    ],
                }),
            ]),
        ],
        workers: None,
        composer: ComposerSpec { placeholder: "Tell the AI what to do next…".into(), ..ComposerSpec::default() },
        session_bar: None,
    }
}

/// Screen `6.2 · Message and session actions` center column.
pub fn actions_center() -> CenterColumnModel {
    failed_step_center(
        "Codex is handling this. Claude is over your 80% limit.",
        ComposerSpec { placeholder: "Reply to Codex…".into(), ..ComposerSpec::default() },
        true,
        Some(true),
        Some(TurnActionsSpec {
            chips: vec![
                ActionChipSpec { label: "Copy".into(), icon: IconName::Copy, active: false },
                ActionChipSpec { label: "Put files back to before this turn".into(), icon: IconName::Rewind, active: true },
            ],
            time: "4:33 PM".into(),
            tip: "Puts src/parser.rs and tests/empty.rs back to how they were before this turn. The chat stays. Turnout asks before it does it.".into(),
            tip_left: 60.0,
        }),
    )
}

/// Helper row pills for `2.4 · Attachment types and overflow` composers.
pub fn overflow_row_pills(scrolled: bool) -> Vec<AttachmentPillSpec> {
    let pill = |kind: AttachKind, name: &str, max_width: Option<f32>, hovered: bool| AttachmentPillSpec {
        kind,
        name: name.into(),
        meta: String::new(),
        removable: true,
        max_width,
        full: String::new(),
        hovered,
    };
    if !scrolled {
        vec![
            pill(AttachKind::Image, "Screenshot 4.38 PM", None, false),
            pill(AttachKind::Log, "test-run.log", None, false),
            pill(AttachKind::Mention, "src/lexer.rs", None, false),
            pill(AttachKind::Folder, "fixtures/", None, false),
            pill(AttachKind::Video, "bug-repro.mov", None, false),
            pill(AttachKind::Log, "bench-after-run2.txt", None, false),
        ]
    } else {
        vec![
            pill(AttachKind::Video, "bug-repro.mov", None, false),
            pill(AttachKind::Log, "bench-before-lexer-rewrite-2026-12-13-run3.txt", Some(180.0), true),
            pill(AttachKind::Log, "bench-after-run1.txt", None, false),
            pill(AttachKind::Doc, "perf-notes.pdf", None, false),
            pill(AttachKind::Code, "bench/main.rs", None, false),
            pill(AttachKind::Paste, "Pasted text", None, false),
        ]
    }
}

fn local_utc_offset_secs() -> i64 {
    static OFFSET: OnceLock<i64> = OnceLock::new();
    *OFFSET.get_or_init(|| {
        let Ok(out) = Command::new("date").arg("+%z").output() else {
            return 0;
        };
        if !out.status.success() {
            return 0;
        }
        let raw = String::from_utf8_lossy(&out.stdout);
        parse_utc_offset_secs(&raw)
    })
}

fn parse_utc_offset_secs(raw: &str) -> i64 {
    let s = raw.trim();
    if s.len() < 5 || !s.is_ascii() {
        return 0;
    }
    let sign = match s.as_bytes()[0] {
        b'+' => 1_i64,
        b'-' => -1_i64,
        _ => return 0,
    };
    let Some(Ok(hours)) = s.get(1..3).map(str::parse::<i64>) else {
        return 0;
    };
    let Some(Ok(mins)) = s.get(3..5).map(str::parse::<i64>) else {
        return 0;
    };
    sign * (hours * 3_600 + mins * 60)
}

/// Maps a live `jev-chat-core` transcript (`messages`), composer mode, busy flag, pending approval
/// and queued messages into Turnout's `CenterColumnModel`.
pub fn center_from_live_chat(
    title: &str,
    messages: &[ChatMessage],
    mode: ChatMode,
    busy: bool,
    draft_text: &str,
    pending_permission: Option<&ChatPermissionPrompt>,
    queued: &[ChatQueuedMessage],
) -> CenterColumnModel {
    center_from_live_chat_in(title, "", messages, mode, busy, draft_text, pending_permission, queued)
}

#[allow(clippy::too_many_arguments)]
fn center_from_live_chat_in(
    title: &str,
    workspace: &str,
    messages: &[ChatMessage],
    mode: ChatMode,
    busy: bool,
    draft_text: &str,
    pending_permission: Option<&ChatPermissionPrompt>,
    queued: &[ChatQueuedMessage],
) -> CenterColumnModel {
    let mut items = Vec::with_capacity(messages.len() + 2);
    let started = messages
        .iter()
        .find_map(|m| m.at_ms)
        .map(|ms| format!("Started {}", format_clock_12h(ms / 1_000, local_utc_offset_secs())))
        .unwrap_or_default();
    items.push(ConversationItem::Heading {
        title: if title.is_empty() { "New session".into() } else { title.into() },
        started,
        menu_open: Some(false),
    });
    for msg in messages {
        match msg.role {
            ChatRole::User => {
                if msg.attachments.is_empty() {
                    items.push(ConversationItem::UserMessage(msg.content.clone()));
                } else {
                    let (rows, att_meta) = sent_attachment_rows(&msg.attachments, msg.at_ms);
                    items.push(ConversationItem::SentMessage {
                        rows,
                        text: msg.content.clone(),
                        meta: att_meta,
                    });
                }
            }
            ChatRole::System => items.push(ConversationItem::RoutingNote {
                mark: ProviderMark::Auto,
                text: msg.content.clone(),
            }),
            ChatRole::Assistant => {
                let mark = match msg.provider.map(|p| format!("{p:?}")) {
                    Some(s) if s.contains("Claude") => ProviderMark::Claude,
                    Some(s) if s.contains("Codex") => ProviderMark::Codex,
                    Some(s) if s.contains("Deepseek") || s.contains("DeepSeek") => ProviderMark::DeepSeek,
                    Some(s) if s.contains("Gemini") || s.contains("Antigravity") => ProviderMark::Antigravity,
                    Some(s) if s.contains("Grok") => ProviderMark::Grok,
                    _ => ProviderMark::Auto,
                };
                let state = match msg.status {
                    ChatTurnStatus::Answered => Status::Done,
                    ChatTurnStatus::Failed | ChatTurnStatus::NoRoute => Status::Failed,
                    ChatTurnStatus::Cancelled => Status::Idle,
                };
                let duration = msg
                    .took_ms
                    .map(|ms| format!("{}:{:02}", (ms / 1000) / 60, (ms / 1000) % 60))
                    .unwrap_or_default();
                let mut blocks = vec![TurnBlock::Header(TurnHeaderKind::Model {
                    mark,
                    name: msg.model.clone().unwrap_or_else(|| "Assistant".into()),
                    time: duration,
                    state: Some(state),
                })];
                if !msg.tool_calls.is_empty() {
                    let total = u32::try_from(msg.tool_calls.len()).unwrap_or(1);
                    let last = msg
                        .tool_calls
                        .last()
                        .map(|t| format_tool_step(&t.summary, workspace, false));
                    let (last_label, last_detail) = last
                        .map(|f| (f.header_label, f.detail))
                        .unwrap_or_default();
                    let step_items = msg
                        .tool_calls
                        .iter()
                        .enumerate()
                        .map(|(idx, t)| {
                            let formatted = format_tool_step(&t.summary, workspace, false);
                            StepListEntry::Row {
                                n: u32::try_from(idx + 1).unwrap_or(1),
                                label: formatted.row_label,
                                state: match t.ok {
                                    Some(false) => StepState::Failed,
                                    _ => StepState::Done,
                                },
                                time: String::new(),
                            }
                        })
                        .collect();
                    blocks.push(TurnBlock::StepBar(StepBarSpec {
                        step: total,
                        total,
                        label: last_label,
                        state,
                        detail: last_detail,
                        open: false,
                        items: step_items,
                    }));
                }
                if !msg.content.is_empty() {
                    blocks.push(TurnBlock::Prose {
                        spans: vec![InlineSpan::Text(msg.content.clone())],
                        streaming: false,
                    });
                }
                if !msg.changed_files.is_empty() {
                    let chips = msg
                        .changed_files
                        .iter()
                        .map(|path| FileChipSpec { path: path.clone(), add: 0, del: 0 })
                        .collect();
                    blocks.push(TurnBlock::Files(chips));
                }
                let turn_time = msg
                    .at_ms
                    .map(|ms| ms.saturating_add(msg.took_ms.unwrap_or(0)))
                    .map(|ms| format_clock_12h(ms / 1_000, local_utc_offset_secs()))
                    .unwrap_or_default();
                let mut action_chips = Vec::new();
                if !msg.content.trim().is_empty() {
                    action_chips.push(ActionChipSpec {
                        label: "Copy".into(),
                        icon: IconName::Copy,
                        active: false,
                    });
                }
                if !msg.changed_files.is_empty() {
                    action_chips.push(ActionChipSpec {
                        label: "Put files back to before this turn".into(),
                        icon: IconName::Rewind,
                        active: false,
                    });
                }
                if !action_chips.is_empty() || !turn_time.is_empty() {
                    blocks.push(TurnBlock::TurnActions(TurnActionsSpec {
                        chips: action_chips,
                        time: turn_time,
                        tip: if msg.changed_files.is_empty() {
                            String::new()
                        } else {
                            format_rewind_tooltip(&msg.changed_files)
                        },
                        tip_left: 68.0,
                    }));
                }
                items.push(ConversationItem::Turn(blocks));
            }
        }
    }
    let mode_str = match mode {
        ChatMode::Ask => "Ask",
        ChatMode::Edit => "Edit",
        ChatMode::Plan => "Plan",
        ChatMode::Auto => "Auto",
    };
    let (approval, top) = if let Some(perm) = pending_permission {
        (
            Some(("Agent".into(), perm.summary.clone())),
            ComposerTop::ApprovalDetail {
                command: perm.summary.clone(),
                where_note: perm.blocked_path.clone().unwrap_or_default(),
                why: format!("Tool: {}", perm.tool),
                always: perm.always_label.clone().unwrap_or_default(),
                note: "First answer counts".into(),
            },
        )
    } else if !queued.is_empty() {
        let q_items = queued
            .iter()
            .enumerate()
            .map(|(i, q)| QueuedItemSpec { n: u32::try_from(i + 1).unwrap_or(1), text: q.prompt.clone(), active: i == 0 })
            .collect();
        (
            None,
            ComposerTop::Queue {
                who: "Agent".into(),
                count: u32::try_from(queued.len()).unwrap_or(0),
                items: q_items,
            },
        )
    } else {
        (None, ComposerTop::None)
    };
    CenterColumnModel {
        items,
        workers: None,
        composer: ComposerSpec {
            placeholder: if busy { "Add to the queue…".into() } else { "Ask anything…".into() },
            text: draft_text.into(),
            provider: ProviderMark::Auto,
            model: "Auto".into(),
            mode: mode_str.into(),
            running: busy,
            queued: u32::try_from(queued.len()).unwrap_or(0),
            approval,
            percent: 0,
            top,
        },
        session_bar: None,
    }
}

fn mark_of_provider_key(key: ProviderKey) -> ProviderMark {
    match key {
        ProviderKey::Claude => ProviderMark::Claude,
        ProviderKey::Codex => ProviderMark::Codex,
        ProviderKey::Antigravity => ProviderMark::Antigravity,
        ProviderKey::DeepSeek => ProviderMark::DeepSeek,
        ProviderKey::Grok => ProviderMark::Grok,
    }
}

fn label_of_provider_key(key: ProviderKey) -> &'static str {
    match key {
        ProviderKey::Claude => "Claude",
        ProviderKey::Codex => "Codex",
        ProviderKey::Antigravity => "Antigravity",
        ProviderKey::DeepSeek => "DeepSeek",
        ProviderKey::Grok => "Grok",
    }
}

/// Maps a full live `ChatSessionState` (including in-flight streaming prose, tools, routing, pin,
/// orchestrate switch, pending approvals, queue, and staged composer attachments) into `CenterColumnModel`.
pub fn center_from_session_state(
    state: &ChatSessionState,
    fallback_title: &str,
    draft_text: &str,
    staged: &[ChatAttachment],
    session_menu_open: bool,
    steps_open: bool,
    elapsed_secs: Option<u64>,
) -> CenterColumnModel {
    center_from_session_state_revealed(
        state,
        fallback_title,
        draft_text,
        staged,
        session_menu_open,
        steps_open,
        elapsed_secs,
        None,
    )
}

/// [`center_from_session_state`] with an optional UTF-8 byte cap for smooth streaming text reveal.
#[allow(clippy::too_many_arguments)]
pub fn center_from_session_state_revealed(
    state: &ChatSessionState,
    fallback_title: &str,
    draft_text: &str,
    staged: &[ChatAttachment],
    session_menu_open: bool,
    steps_open: bool,
    elapsed_secs: Option<u64>,
    streaming_reveal_bytes: Option<usize>,
) -> CenterColumnModel {
    let title = state
        .title
        .as_deref()
        .filter(|t| !t.trim().is_empty())
        .or_else(|| {
            state
                .messages
                .iter()
                .find(|m| m.role == ChatRole::User)
                .map(|m| m.content.lines().next().unwrap_or_default().trim())
                .filter(|t| !t.is_empty())
        })
        .unwrap_or(fallback_title);

    let mut model = center_from_live_chat_in(
        title,
        &state.workspace,
        &state.messages,
        state.mode,
        state.busy,
        draft_text,
        state.pending_permission.as_ref(),
        &state.queued,
    );
    if let Some(ConversationItem::Heading { menu_open, .. }) = model.items.first_mut() {
        *menu_open = Some(session_menu_open);
    }

    for item in &mut model.items {
        if let ConversationItem::Turn(blocks) = item {
            for block in blocks {
                if let TurnBlock::Prose { spans, streaming } = block {
                    if let [InlineSpan::Text(t)] = spans.as_slice() {
                        *block = TurnBlock::Markdown {
                            blocks: parse_markdown(t),
                            streaming: *streaming,
                        };
                    } else {
                        let joined: String = spans
                            .iter()
                            .map(|s| match s {
                                InlineSpan::Text(t) => t.clone(),
                                InlineSpan::Code(c) => format!("`{c}`"),
                            })
                            .collect();
                        *block = TurnBlock::Markdown {
                            blocks: parse_markdown(&joined),
                            streaming: *streaming,
                        };
                    }
                }
            }
        }
    }

    if state.messages.is_empty() && !state.busy {
        model.items.push(ConversationItem::InfoNote {
            icon: IconName::Auto,
            title: "Ready in this folder".into(),
            text: format!(
                "Working in {}. Type a message below, press / or ⌘K for commands, or pick a saved session on the left.",
                state.workspace
            ),
        });
    }

    if state.busy {
        let (mark, who) = match &state.active_route {
            Some(r) => (
                mark_of_provider_key(r.provider),
                if r.model.is_empty() {
                    label_of_provider_key(r.provider).to_owned()
                } else {
                    r.model.clone()
                },
            ),
            None => (ProviderMark::Auto, "Routing…".to_owned()),
        };
        if let Some(route) = &state.active_route {
            let reason = format_routing_note(&who, &route.reason);
            if !reason.is_empty() {
                model.items.push(ConversationItem::RoutingNote {
                    mark: mark_of_provider_key(route.provider),
                    text: reason,
                });
            }
        }
        let mut seen_info: Vec<String> = Vec::new();
        let mut failover_notes: Vec<String> = Vec::new();
        for note in &state.notes {
            match classify_live_note(note, &who) {
                LiveNoteKind::Ignore => {}
                LiveNoteKind::Failover(msg) => {
                    if !failover_notes.contains(&msg) {
                        failover_notes.push(msg);
                    }
                }
                LiveNoteKind::Info(msg) => {
                    if !seen_info.contains(&msg) {
                        seen_info.push(msg.clone());
                        model.items.push(ConversationItem::RoutingNote {
                            mark: ProviderMark::Auto,
                            text: msg,
                        });
                    }
                }
            }
        }

        let turn_state = if state.pending_permission.is_some() {
            Status::Needs
        } else {
            Status::Working
        };
        let elapsed = elapsed_secs
            .map(|s| format!("{}:{:02}", s / 60, s % 60))
            .unwrap_or_default();
        let mut live_blocks: Vec<TurnBlock> = failover_notes
            .into_iter()
            .map(|text| TurnBlock::SwitchNote { text, open: false })
            .collect();
        live_blocks.push(TurnBlock::Header(TurnHeaderKind::Model {
            mark,
            name: who,
            time: elapsed,
            state: Some(turn_state),
        }));
        if !state.streaming_tools.is_empty() {
            let total = u32::try_from(state.streaming_tools.len()).unwrap_or(1);
            let last_tool = state.streaming_tools.last();
            let last_active = last_tool.is_some_and(|t| t.ok.is_none());
            let (last_label, last_detail) = last_tool
                .map(|t| format_tool_step(&t.summary, &state.workspace, last_active))
                .map(|f| (f.header_label, f.detail))
                .unwrap_or_default();
            let step_items = state
                .streaming_tools
                .iter()
                .enumerate()
                .map(|(idx, t)| {
                    let is_current = t.ok.is_none() && idx + 1 == state.streaming_tools.len();
                    let formatted = format_tool_step(&t.summary, &state.workspace, is_current);
                    StepListEntry::Row {
                        n: u32::try_from(idx + 1).unwrap_or(1),
                        label: formatted.row_label,
                        state: match t.ok {
                            Some(true) => StepState::Done,
                            Some(false) => StepState::Failed,
                            None if is_current => StepState::Current,
                            None => StepState::Done,
                        },
                        time: String::new(),
                    }
                })
                .collect();
            live_blocks.push(TurnBlock::StepBar(StepBarSpec {
                step: total,
                total,
                label: last_label,
                state: turn_state,
                detail: last_detail,
                open: steps_open,
                items: step_items,
            }));
        }
        if !state.streaming_text.is_empty() {
            let shown_text = match streaming_reveal_bytes {
                Some(limit) if limit < state.streaming_text.len() => {
                    let mut end = limit;
                    while end > 0 && !state.streaming_text.is_char_boundary(end) {
                        end -= 1;
                    }
                    &state.streaming_text[..end]
                }
                _ => state.streaming_text.as_str(),
            };
            live_blocks.push(TurnBlock::Markdown {
                blocks: parse_streaming_markdown(shown_text),
                streaming: true,
            });
        } else if !state.streaming_thinking.is_empty() {
            let latest = state
                .streaming_thinking
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .map(|l| l.trim())
                .unwrap_or("Thinking…");
            live_blocks.push(TurnBlock::Thinking(latest.to_owned()));
        } else if state.streaming_tools.is_empty() {
            live_blocks.push(TurnBlock::Thinking("Thinking…".to_owned()));
        }
        model.items.push(ConversationItem::Turn(live_blocks));
    }

    let (pin_mark, pin_label) = match &state.pin {
        ChatPin::Auto => (ProviderMark::Auto, "Auto".to_owned()),
        ChatPin::Provider { provider } => (
            mark_of_provider_key(*provider),
            label_of_provider_key(*provider).to_owned(),
        ),
        ChatPin::Model { provider, model: m } => (mark_of_provider_key(*provider), m.clone()),
    };
    model.composer.provider = pin_mark;
    model.composer.model = pin_label;

    model.composer.percent = state
        .messages
        .iter()
        .rev()
        .filter(|m| m.role == ChatRole::Assistant)
        .find_map(|m| m.usage.as_ref())
        .and_then(|u| {
            let used = u.context_tokens?;
            let window = u.context_window.filter(|w| *w > 0)?;
            u8::try_from((used.saturating_mul(100) / window).min(100)).ok()
        })
        .unwrap_or(0);

    if matches!(model.composer.top, ComposerTop::None) && !staged.is_empty() {
        model.composer.top = ComposerTop::Attachments(composer_attachments_from_staged(staged));
    }

    model.session_bar = state.orchestrate.then(|| SessionBarSpec {
        effort: "High".into(),
        orchestrate: true,
    });
    model
}

fn code_language_label(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "rs" => "Rust",
        "ts" | "tsx" => "TypeScript",
        "js" | "jsx" | "mjs" | "cjs" => "JavaScript",
        "py" => "Python",
        "go" => "Go",
        "json" => "JSON",
        "toml" => "TOML",
        "yaml" | "yml" => "YAML",
        "sh" | "zsh" | "bash" => "Shell",
        "html" => "HTML",
        "css" => "CSS",
        "sql" => "SQL",
        "c" | "h" => "C",
        "cpp" | "cc" | "hpp" => "C++",
        "java" => "Java",
        "rb" => "Ruby",
        "swift" => "Swift",
        _ => "Code",
    }
}

fn describe_attachment(a: &ChatAttachment) -> (AttachKind, String) {
    let is_folder = a.kind == ChatAttachmentKind::File && a.bytes == 0 && Path::new(&a.path).is_dir();
    let kind = attach_kind_for_name(
        &a.name,
        a.kind == ChatAttachmentKind::Image,
        a.kind == ChatAttachmentKind::Text,
        is_folder,
    );
    let size = (a.bytes > 0).then(|| format_attachment_size(a.bytes));
    let lines = a.lines.map(|n| format!("{n} lines"));
    let detail = lines.or(size);
    let join = |prefix: &str| match &detail {
        Some(d) => format!("{prefix} · {d}"),
        None => prefix.to_owned(),
    };
    let meta = match kind {
        AttachKind::Image => join("Image"),
        AttachKind::Video => join("Video"),
        AttachKind::Doc => {
            let prefix = if a.name.to_ascii_lowercase().ends_with(".pdf") { "PDF" } else { "Document" };
            join(prefix)
        }
        AttachKind::Code => join(code_language_label(&a.name)),
        AttachKind::Log => join("Text"),
        AttachKind::Folder => "Folder".into(),
        AttachKind::Paste => detail.unwrap_or_else(|| "Pasted text".into()),
        AttachKind::Mention => "File in this folder".into(),
        AttachKind::File => detail.unwrap_or_default(),
        AttachKind::Adding => join("Adding…"),
        AttachKind::Failed => "Couldn't read this file".into(),
    };
    (kind, meta)
}

fn sent_attachment_rows(attachments: &[ChatAttachment], at_ms: Option<u64>) -> (Vec<Vec<SentItem>>, String) {
    const MAX_MEDIA_TILES: usize = 3;
    const MAX_FILE_PILLS: usize = 3;

    let mut media: Vec<(&ChatAttachment, AttachKind)> = Vec::new();
    let mut files: Vec<(&ChatAttachment, AttachKind)> = Vec::new();
    for a in attachments {
        let (kind, _) = describe_attachment(a);
        if matches!(kind, AttachKind::Image | AttachKind::Video) {
            media.push((a, kind));
        } else {
            files.push((a, kind));
        }
    }

    let mut rows: Vec<Vec<SentItem>> = Vec::new();
    let hidden_media = media.len().saturating_sub(MAX_MEDIA_TILES);
    let hidden_files = files.len().saturating_sub(MAX_FILE_PILLS);
    let hidden_total = hidden_media + hidden_files;

    if !media.is_empty() {
        let single_media = media.len() == 1;
        let (tile_w, tile_h) = if single_media { (176.0, 110.0) } else { (104.0, 72.0) };
        let media_row: Vec<SentItem> = media
            .iter()
            .take(MAX_MEDIA_TILES)
            .map(|(a, kind)| SentItem::MediaTile {
                kind: if *kind == AttachKind::Video { MediaKind::Video } else { MediaKind::Image },
                width: tile_w,
                height: tile_h,
                duration: String::new(),
                path: (!a.path.is_empty()).then(|| a.path.clone()),
            })
            .collect();
        rows.push(media_row);
    }

    let mut file_row: Vec<SentItem> = files
        .iter()
        .take(MAX_FILE_PILLS)
        .map(|(a, kind)| SentItem::Pill {
            kind: *kind,
            name: a.name.clone(),
            meta: String::new(),
            full: a.name.clone(),
            hovered: false,
        })
        .collect();
    if hidden_total > 0 {
        file_row.push(SentItem::MoreChip {
            label: format!("+{hidden_total} more"),
            open: false,
        });
    }
    if !file_row.is_empty() {
        rows.push(file_row);
    }

    let time_str = at_ms
        .map(|ms| format_clock_12h(ms / 1_000, local_utc_offset_secs()))
        .unwrap_or_default();
    let count_str = if attachments.len() > 1 {
        format!("{} attachments", attachments.len())
    } else {
        String::new()
    };
    let meta = match (count_str.is_empty(), time_str.is_empty()) {
        (false, false) => format!("{count_str} · {time_str}"),
        (false, true) => count_str,
        (true, false) => time_str,
        (true, true) => String::new(),
    };
    (rows, meta)
}

/// Converts staged [`ChatAttachment`] items into Turnout composer chips.
pub fn composer_attachments_from_staged(staged: &[ChatAttachment]) -> Vec<ComposerAttachment> {
    staged
        .iter()
        .map(|a| {
            let (kind, meta) = describe_attachment(a);
            ComposerAttachment {
                kind,
                name: a.name.clone(),
                meta,
                progress: 100,
                path: (!a.path.is_empty()).then(|| a.path.clone()),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_menu_fixture_contains_twenty_commands_across_four_groups() {
        let (_, menu) = command_menu_fixture();
        let groups = menu.entries.iter().filter(|e| matches!(e, CommandMenuEntry::Group(_))).count();
        let cmds = menu.entries.iter().filter(|e| matches!(e, CommandMenuEntry::Command { .. })).count();
        assert_eq!(groups, 4);
        assert_eq!(cmds, 20);
    }

    #[test]
    fn live_chat_mapper_builds_heading_and_composer_mode() {
        let model = center_from_live_chat("Parser fix", &[], ChatMode::Plan, false, "hello", None, &[]);
        assert_eq!(model.composer.mode, "Plan");
        assert_eq!(model.composer.text, "hello");
        assert_eq!(model.items.len(), 1);
    }

    #[test]
    fn live_chat_mapper_renders_sent_user_attachments() {
        let msg = ChatMessage {
            id: 1,
            role: ChatRole::User,
            content: "Check this screenshot".into(),
            provider: None,
            model: None,
            route_reason: None,
            tool_calls: Vec::new(),
            thinking: None,
            changed_files: Vec::new(),
            status: ChatTurnStatus::Answered,
            usage: None,
            attachments: vec![
                ChatAttachment {
                    name: "shot.png".into(),
                    path: "/tmp/shot.png".into(),
                    kind: ChatAttachmentKind::Image,
                    bytes: 12_400,
                    lines: None,
                },
                ChatAttachment {
                    name: "Pasted text".into(),
                    path: "/tmp/pasted-text-1.txt".into(),
                    kind: ChatAttachmentKind::Text,
                    bytes: 3_000,
                    lines: Some(42),
                },
            ],
            took_ms: None,
            at_ms: None,
        };
        let model = center_from_live_chat("Fix", &[msg], ChatMode::Ask, false, "", None, &[]);
        match &model.items[1] {
            ConversationItem::SentMessage { rows, text, meta } => {
                assert_eq!(text, "Check this screenshot");
                assert_eq!(meta, "2 attachments");
                assert_eq!(rows.len(), 2);
                assert_eq!(rows[0].len(), 1);
                assert!(matches!(
                    &rows[0][0],
                    SentItem::MediaTile { kind: MediaKind::Image, width, height, path: Some(p), .. }
                        if (*width - 176.0).abs() < 0.1 && (*height - 110.0).abs() < 0.1 && p == "/tmp/shot.png"
                ));
                assert_eq!(rows[1].len(), 1);
                assert!(matches!(
                    &rows[1][0],
                    SentItem::Pill { kind: AttachKind::Paste, name, .. } if name == "Pasted text"
                ));
            }
            other => panic!("expected SentMessage, got {other:?}"),
        }
    }

    #[test]
    fn sent_attachments_cap_at_three_media_three_files_plus_more_chip() {
        let mut attachments = Vec::new();
        for i in 0..4 {
            attachments.push(ChatAttachment {
                name: format!("shot-{i}.png"),
                path: format!("/tmp/shot-{i}.png"),
                kind: ChatAttachmentKind::Image,
                bytes: 10_000,
                lines: None,
            });
        }
        for i in 0..5 {
            attachments.push(ChatAttachment {
                name: format!("file-{i}.rs"),
                path: format!("/tmp/file-{i}.rs"),
                kind: ChatAttachmentKind::File,
                bytes: 2_000,
                lines: Some(40),
            });
        }
        let (rows, meta) = sent_attachment_rows(&attachments, None);
        assert_eq!(meta, "9 attachments");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].len(), 3);
        assert_eq!(rows[1].len(), 4);
        assert!(matches!(&rows[1][3], SentItem::MoreChip { label, open: false } if label == "+3 more"));
    }

    #[test]
    fn in_flight_steps_default_open_and_finished_steps_default_closed() {
        let tool = jev_chat_core::ipc::ChatToolCall {
            summary: "Read src/lib.rs".into(),
            ok: Some(true),
            output_preview: None,
            edit: None,
        };
        let finished_msg = ChatMessage {
            id: 1,
            role: ChatRole::Assistant,
            content: "Done.".into(),
            provider: Some(ProviderKey::Claude),
            model: Some("Claude".into()),
            route_reason: None,
            tool_calls: vec![tool],
            thinking: None,
            changed_files: Vec::new(),
            status: ChatTurnStatus::Answered,
            usage: None,
            attachments: Vec::new(),
            took_ms: Some(1_000),
            at_ms: None,
        };
        let mut state = ChatSessionState::fresh("/tmp".into(), Vec::new(), jev_chat_core::choices::ChatChoices::default());
        state.title = Some("Test".into());
        state.busy = true;
        state.messages = vec![finished_msg];
        state.streaming_tools = vec![jev_chat_core::ipc::ChatToolCall {
            summary: "cargo test".into(),
            ok: None,
            output_preview: None,
            edit: None,
        }];
        let model = center_from_session_state(&state, "Test", "", &[], false, true, Some(2));
        let bars: Vec<&StepBarSpec> = model
            .items
            .iter()
            .filter_map(|item| match item {
                ConversationItem::Turn(blocks) => blocks.iter().find_map(|b| match b {
                    TurnBlock::StepBar(bar) => Some(bar),
                    _ => None,
                }),
                _ => None,
            })
            .collect();
        assert_eq!(bars.len(), 2);
        assert!(!bars[0].open, "completed turn steps should default closed");
        assert!(bars[1].open, "in-flight turn steps should default open");
    }

    #[test]
    fn parse_utc_offset_handles_valid_and_non_ascii_inputs() {
        assert_eq!(parse_utc_offset_secs("+0700\n"), 7 * 3600);
        assert_eq!(parse_utc_offset_secs("-0530"), -(5 * 3600 + 30 * 60));
        assert_eq!(parse_utc_offset_secs("+日本語"), 0);
        assert_eq!(parse_utc_offset_secs(""), 0);
    }

    #[test]
    fn composer_percent_uses_last_request_context_and_model_window() {
        let mut msg = ChatMessage {
            id: 1,
            role: ChatRole::Assistant,
            content: "Done.".into(),
            provider: Some(ProviderKey::Antigravity),
            model: Some("gemini-4-neon".into()),
            route_reason: None,
            tool_calls: Vec::new(),
            thinking: None,
            changed_files: Vec::new(),
            status: ChatTurnStatus::Answered,
            usage: Some(jev_chat_core::ipc::ChatUsage {
                input_tokens: 72_000,
                output_tokens: 1_500,
                cache_read_tokens: 50_000,
                context_tokens: Some(15_000),
                context_window: Some(1_000_000),
            }),
            attachments: Vec::new(),
            took_ms: Some(1_000),
            at_ms: None,
        };
        let mut state = ChatSessionState::fresh("/tmp".into(), Vec::new(), jev_chat_core::choices::ChatChoices::default());
        state.messages = vec![msg.clone()];
        let model = center_from_session_state(&state, "Test", "", &[], false, true, None);
        assert_eq!(model.composer.percent, 1);

        msg.usage.as_mut().unwrap().context_tokens = None;
        state.messages = vec![msg];
        let unknown = center_from_session_state(&state, "Test", "", &[], false, true, None);
        assert_eq!(unknown.composer.percent, 0);
    }
}
