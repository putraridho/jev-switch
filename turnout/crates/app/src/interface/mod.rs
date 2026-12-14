//! GPUI `TurnoutShell` view, window launcher and frame-capture runner.

pub mod live;

use gpui::{
    div, point, prelude::*, px, size, AnyElement, App, Bounds, Context, Div, Render, Window, WindowBounds,
    WindowOptions,
};
use turnout_conversation::infrastructure::{
    actions_center, ai_question_center, approve_command_center, attachment_preview_fixture,
    attachments_center, command_menu_fixture, failed_step_center, model_switched_center,
    narrow_center, no_model_finished_center, orchestrating_center, queued_center,
    sent_attachments_center, shared_terminal_center, working_center,
};
use turnout_conversation::{
    render_attachment_preview, render_attachment_types_sheet, render_center_column,
    render_command_menu, render_model_menus, render_session_actions_menu, CenterColumnModel,
    ComposerSpec,
};
use turnout_details::infrastructure::{
    default_details, orchestrating_details, review_changes_fixture, shared_terminal_details,
};
use turnout_details::{
    render_details_pane, render_review_changes_center, render_review_changes_side, DetailsSidebar,
};
use turnout_kit::infrastructure::fonts;
use turnout_kit::interface::parts::{overlay, title_bar, window_shell};
use turnout_kit::{Palette, ProviderMark, Status, ThemeMode, TurnoutAssets};
use turnout_sessions::infrastructure::{
    default_sidebar, review_changes_sidebar, shared_terminal_sidebar,
};
use turnout_sessions::{
    render_narrow_switcher, render_sessions_pane, render_terminal_presence, NarrowSwitcher,
    SessionsSidebar,
};
use turnout_settings::infrastructure::{appearance_fixture, first_run_fixture, whats_new_fixture};
use turnout_settings::{render_first_run_window, render_settings_window};

use crate::application::{LaunchOptions, LiveServices};
use crate::domain::ScreenSlug;
use crate::infrastructure::LiveHandle;
use crate::interface::live::LiveUiState;

/// Root GPUI view of Turnout.
pub struct TurnoutShell {
    pub(crate) mode: ThemeMode,
    pub(crate) screen: Option<ScreenSlug>,
    pub(crate) left_open: bool,
    pub(crate) right_open: bool,
    pub(crate) live: Option<LiveUiState>,
    live_sessions: Option<SessionsSidebar>,
    live_center: Option<CenterColumnModel>,
    live_details: Option<DetailsSidebar>,
}

impl TurnoutShell {
    /// Constructs a `TurnoutShell` for a design screen or static read-only services.
    pub fn new(mode: ThemeMode, screen: Option<ScreenSlug>, live: Option<&LiveServices>) -> Self {
        Self {
            mode,
            screen,
            left_open: true,
            right_open: true,
            live: None,
            live_sessions: live.map(|s| s.sessions.load_sidebar()),
            live_center: live.map(|s| s.conversation.load_center()),
            live_details: live.map(|s| s.details.load_details()),
        }
    }

    /// Constructs an interactive `TurnoutShell` wired to live `jev-chat-io`, `jev-usage-io` and git.
    pub fn new_live(mode: ThemeMode, handle: LiveHandle, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let prefs = crate::infrastructure::load_prefs();
        let saved_mode = if mode == ThemeMode::Dark { prefs.theme } else { mode };
        let state = LiveUiState::new(handle, window, cx);
        Self {
            mode: saved_mode,
            screen: None,
            left_open: true,
            right_open: true,
            live: Some(state),
            live_sessions: None,
            live_center: None,
            live_details: None,
        }
    }

    /// Switches the active design screen and notifies GPUI.
    pub fn set_screen(&mut self, screen: ScreenSlug, cx: &mut Context<Self>) {
        self.screen = Some(screen);
        cx.notify();
    }
}

impl Render for TurnoutShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let vp = window.viewport_size();
        let (w, h) = (f32::from(vp.width), f32::from(vp.height));
        let p = Palette::for_mode(self.mode);
        if let Some(slug) = self.screen {
            return render_design_screen(slug, w, h, &p).into_any_element();
        }
        if self.live.is_some() {
            return self.render_interactive(w, h, &p, window, cx);
        }
        render_live_shell(
            w,
            h,
            self.left_open,
            self.right_open,
            self.live_sessions.as_ref(),
            self.live_center.as_ref(),
            self.live_details.as_ref(),
            &p,
        )
        .into_any_element()
    }
}

#[allow(clippy::too_many_arguments)]
fn render_live_shell(
    width: f32,
    height: f32,
    left_open: bool,
    right_open: bool,
    sessions: Option<&SessionsSidebar>,
    center: Option<&CenterColumnModel>,
    details: Option<&DetailsSidebar>,
    p: &Palette,
) -> Div {
    let fallback_sessions = default_sidebar("New session", "", Status::Idle);
    let fallback_center = working_center(false, "Automatic routing across connected providers.", "Ask anything…");
    let fallback_details = default_details();
    let show_left = left_open && width >= 860.0;
    let show_right = right_open && width >= 1040.0;
    let mut body = div();
    if show_left {
        body = body.child(render_sessions_pane(sessions.unwrap_or(&fallback_sessions), p));
    }
    body = body.child(render_center_column(center.unwrap_or(&fallback_center), p));
    if show_right {
        body = body.child(render_details_pane(details.unwrap_or(&fallback_details), p));
    }
    window_shell(
        width,
        height,
        title_bar("Turnout", 0, 0, 0, show_left, show_right, p).into_any_element(),
        body,
        Vec::new(),
        p,
    )
}

#[allow(clippy::too_many_arguments)]
fn std_window(
    width: f32,
    height: f32,
    title: &str,
    files: u32,
    add: u32,
    del: u32,
    left: Option<Div>,
    center: Div,
    right: Option<Div>,
    overlays: Vec<AnyElement>,
    p: &Palette,
) -> Div {
    let left_open = left.is_some();
    let right_open = right.is_some();
    let mut body = div();
    if let Some(l) = left {
        body = body.child(l);
    }
    body = body.child(center);
    if let Some(r) = right {
        body = body.child(r);
    }
    window_shell(
        width,
        height,
        title_bar(title.to_owned(), files, add, del, left_open, right_open, p).into_any_element(),
        body,
        overlays,
        p,
    )
}

/// Renders any of the 23 canonical Turnout design screens at `(width, height)`.
pub fn render_design_screen(slug: ScreenSlug, width: f32, height: f32, p: &Palette) -> Div {
    match slug {
        ScreenSlug::FirstRun => render_first_run_window(&first_run_fixture(), width, height, p),
        ScreenSlug::SettingsAppearance => render_settings_window(&appearance_fixture(), width, height, p),
        ScreenSlug::SettingsWhatsNew => render_settings_window(&whats_new_fixture(), width, height, p),
        ScreenSlug::AttachmentTypes => render_attachment_types_sheet(width, p),
        ScreenSlug::SharedTerminal => std_window(
            width,
            height,
            "Turnout",
            2,
            21,
            1,
            Some(render_sessions_pane(&shared_terminal_sidebar(), p)),
            render_center_column(&shared_terminal_center(), p),
            Some(render_details_pane(&shared_terminal_details(), p)),
            vec![overlay(1036.0, 8.0, render_terminal_presence("Also open in terminal", p)).into_any_element()],
            p,
        ),
        ScreenSlug::Folded => std_window(
            width,
            height,
            "Turnout",
            2,
            21,
            1,
            None,
            render_center_column(
                &working_center(
                    false,
                    "Codex is handling this. Claude is over your 80% limit.",
                    "Queue a message for when Codex finishes this turn…",
                ),
                p,
            ),
            None,
            Vec::new(),
            p,
        ),
        ScreenSlug::Narrow => std_window(
            width,
            height,
            "",
            0,
            21,
            1,
            None,
            render_center_column(&narrow_center(), p),
            None,
            vec![overlay(
                120.0,
                8.0,
                render_narrow_switcher(
                    &NarrowSwitcher {
                        title: "Empty input error".into(),
                        status: Status::Needs,
                        count: "1 needs you".into(),
                    },
                    p,
                ),
            )
            .into_any_element()],
            p,
        ),
        ScreenSlug::CommandMenu => {
            let (center, menu) = command_menu_fixture();
            std_window(
                width,
                height,
                "Turnout",
                2,
                21,
                1,
                Some(render_sessions_pane(&default_sidebar("Empty input error", "2 tests failed", Status::Failed), p)),
                render_center_column(&center, p),
                Some(render_details_pane(&default_details(), p)),
                vec![overlay(280.0, 150.0, render_command_menu(&menu, p)).into_any_element()],
                p,
            )
        }
        ScreenSlug::ModelMenu => {
            let center = failed_step_center(
                "Codex is handling this. Claude is over your 80% limit.",
                ComposerSpec {
                    text: "Fix the 2 tests, then make the lexer return the same error for blank input".into(),
                    provider: ProviderMark::Codex,
                    model: "GPT-6.1 Sol · High".into(),
                    ..ComposerSpec::default()
                },
                false,
                None,
                None,
            );
            let (main_menu, sub_menu) = render_model_menus(p);
            std_window(
                width,
                height,
                "Turnout",
                2,
                21,
                1,
                Some(render_sessions_pane(&default_sidebar("Empty input error", "2 tests failed", Status::Failed), p)),
                render_center_column(&center, p),
                Some(render_details_pane(&default_details(), p)),
                vec![
                    overlay(505.0, 584.0, main_menu).into_any_element(),
                    overlay(733.0, 642.0, sub_menu).into_any_element(),
                ],
                p,
            )
        }
        ScreenSlug::Attachments => std_window(
            width,
            height,
            "Turnout",
            2,
            21,
            1,
            Some(render_sessions_pane(&default_sidebar("Empty input error", "2 tests failed", Status::Failed), p)),
            render_center_column(&attachments_center(), p),
            Some(render_details_pane(&default_details(), p)),
            Vec::new(),
            p,
        ),
        ScreenSlug::SentAttachments => std_window(
            width,
            height,
            "Turnout",
            2,
            21,
            1,
            Some(render_sessions_pane(&default_sidebar("Empty input error", "Codex is reading your files", Status::Working), p)),
            render_center_column(&sent_attachments_center(), p),
            Some(render_details_pane(&default_details(), p)),
            Vec::new(),
            p,
        ),
        ScreenSlug::AttachmentPreview => std_window(
            width,
            height,
            "Turnout",
            2,
            21,
            1,
            Some(render_sessions_pane(&default_sidebar("Empty input error", "Codex is reading your files", Status::Working), p)),
            render_center_column(&sent_attachments_center(), p),
            Some(render_details_pane(&default_details(), p)),
            vec![overlay(0.0, 44.0, render_attachment_preview(&attachment_preview_fixture(), p)).into_any_element()],
            p,
        ),
        ScreenSlug::Working => std_window(
            width,
            height,
            "Turnout",
            2,
            21,
            1,
            Some(render_sessions_pane(&default_sidebar("Empty input error", "Step 47 of 120", Status::Working), p)),
            render_center_column(
                &working_center(
                    true,
                    "Codex is handling this because Claude is past 80% of its limit.",
                    "Add to the queue…",
                ),
                p,
            ),
            Some(render_details_pane(&default_details(), p)),
            Vec::new(),
            p,
        ),
        ScreenSlug::Queued => std_window(
            width,
            height,
            "Turnout",
            2,
            21,
            1,
            Some(render_sessions_pane(&default_sidebar("Empty input error", "Codex is running the tests", Status::Working), p)),
            render_center_column(&queued_center(), p),
            Some(render_details_pane(&default_details(), p)),
            Vec::new(),
            p,
        ),
        ScreenSlug::Orchestrating => std_window(
            width,
            height,
            "Turnout",
            2,
            21,
            1,
            Some(render_sessions_pane(&default_sidebar("Blank input, everywhere", "Team of 3 working", Status::Working), p)),
            render_center_column(&orchestrating_center(), p),
            Some(render_details_pane(&orchestrating_details(), p)),
            Vec::new(),
            p,
        ),
        ScreenSlug::ApproveCommand => std_window(
            width,
            height,
            "Turnout",
            2,
            21,
            1,
            Some(render_sessions_pane(&default_sidebar("Empty input error", "Waiting for you to run the tests", Status::Needs), p)),
            render_center_column(&approve_command_center(), p),
            Some(render_details_pane(&default_details(), p)),
            Vec::new(),
            p,
        ),
        ScreenSlug::AiQuestion => std_window(
            width,
            height,
            "Turnout",
            2,
            21,
            1,
            Some(render_sessions_pane(&default_sidebar("Empty input error", "Codex is asking you a question", Status::Needs), p)),
            render_center_column(&ai_question_center(), p),
            Some(render_details_pane(&default_details(), p)),
            Vec::new(),
            p,
        ),
        ScreenSlug::ModelSwitched => std_window(
            width,
            height,
            "Turnout",
            2,
            21,
            1,
            Some(render_sessions_pane(&default_sidebar("Empty input error", "DeepSeek is running the tests", Status::Working), p)),
            render_center_column(&model_switched_center(false), p),
            Some(render_details_pane(&default_details(), p)),
            Vec::new(),
            p,
        ),
        ScreenSlug::ModelSwitchDetails => std_window(
            width,
            height,
            "Turnout",
            2,
            21,
            1,
            Some(render_sessions_pane(&default_sidebar("Empty input error", "DeepSeek is running the tests", Status::Working), p)),
            render_center_column(&model_switched_center(true), p),
            Some(render_details_pane(&default_details(), p)),
            Vec::new(),
            p,
        ),
        ScreenSlug::StepFailed => std_window(
            width,
            height,
            "Turnout",
            2,
            21,
            1,
            Some(render_sessions_pane(&default_sidebar("Empty input error", "2 tests failed", Status::Failed), p)),
            render_center_column(
                &failed_step_center(
                    "Routed to Codex because Claude is past 80% of its limit.",
                    ComposerSpec {
                        placeholder: "Or tell Codex what to do instead…".into(),
                        ..ComposerSpec::default()
                    },
                    false,
                    None,
                    None,
                ),
                p,
            ),
            Some(render_details_pane(&default_details(), p)),
            Vec::new(),
            p,
        ),
        ScreenSlug::NoModelFinished => std_window(
            width,
            height,
            "Turnout",
            2,
            21,
            1,
            Some(render_sessions_pane(&default_sidebar("Empty input error", "No model could finish", Status::Failed), p)),
            render_center_column(&no_model_finished_center(), p),
            Some(render_details_pane(&default_details(), p)),
            Vec::new(),
            p,
        ),
        ScreenSlug::ReviewChanges => {
            let rc = review_changes_fixture();
            std_window(
                width,
                height,
                "Turnout",
                2,
                21,
                1,
                Some(render_sessions_pane(&review_changes_sidebar(), p)),
                render_review_changes_center(&rc, p),
                Some(render_review_changes_side(&rc, p)),
                Vec::new(),
                p,
            )
        }
        ScreenSlug::Actions => std_window(
            width,
            height,
            "Turnout",
            2,
            21,
            1,
            Some(render_sessions_pane(&default_sidebar("Empty input error", "2 tests failed", Status::Failed), p)),
            render_center_column(&actions_center(), p),
            Some(render_details_pane(&default_details(), p)),
            vec![overlay(820.0, 112.0, render_session_actions_menu(p)).into_any_element()],
            p,
        ),
    }
}

/// Launches the Turnout GPUI application according to `opts`.
pub fn launch(opts: LaunchOptions) {
    let is_capture = opts.capture.is_some() || opts.capture_all.is_some();
    let live_handle = if opts.screen.is_none() && !is_capture {
        match LiveHandle::start() {
            Ok(h) => Some(h),
            Err(why) => {
                eprintln!("turnout: live service fallback ({why})");
                None
            }
        }
    } else {
        None
    };
    let fallback_live = (opts.screen.is_none() && !is_capture && live_handle.is_none())
        .then(crate::infrastructure::build_live_services);
    let (init_w, init_h) = opts.initial_size();
    let app = gpui_platform::application().with_assets(TurnoutAssets);
    app.run(move |cx: &mut App| {
        if let Err(why) = fonts::load(cx) {
            eprintln!("turnout: failed to load bundled fonts: {why}");
            std::process::exit(1);
        }
        cx.set_text_rendering_mode(gpui::TextRenderingMode::Grayscale);
        live::bind_keys(cx);
        cx.activate(true);
        let bounds = Bounds::centered(None, size(px(init_w), px(init_h)), cx);
        let capture_single = opts.capture.clone();
        let capture_batch = opts.capture_all.clone();
        let mode = opts.mode;
        let screen = opts.screen;
        let live_h = live_handle.clone();
        let open_task = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                app_id: Some("turnout".to_owned()),
                titlebar: if capture_single.is_some() || capture_batch.is_some() {
                    None
                } else {
                    Some(gpui::TitlebarOptions {
                        title: Some("Turnout".into()),
                        appears_transparent: true,
                        traffic_light_position: Some(point(px(16.0), px(15.0))),
                    })
                },
                window_min_size: Some(size(px(360.0), px(400.0))),
                ..Default::default()
            },
            move |window, cx| {
                if let Some(h) = live_h.clone() {
                    cx.new(|cx| TurnoutShell::new_live(mode, h, window, cx))
                } else {
                    cx.new(|_| TurnoutShell::new(mode, screen, fallback_live.as_ref()))
                }
            },
        );
        if capture_single.is_some() || capture_batch.is_some() {
            schedule_captures(open_task, capture_single, capture_batch, cx);
        } else {
            open_task.detach_and_log_err(cx);
        }
    });
}

#[cfg(feature = "capture")]
fn schedule_captures(
    open_task: gpui::Task<gpui::Result<gpui::WindowHandle<TurnoutShell>>>,
    single: Option<String>,
    batch: Option<(String, String)>,
    cx: &mut App,
) {
    use std::path::PathBuf;
    use std::time::Duration;

    use crate::domain::parse_frames_manifest;
    use crate::infrastructure::save_scaled_png;

    cx.spawn(async move |cx| {
        let Ok(handle) = open_task.await else {
            eprintln!("turnout: failed to open window");
            std::process::exit(1);
        };
        cx.background_executor().timer(Duration::from_millis(350)).await;
        if let Some(out_path) = single {
            let res = cx.update(|cx| {
                handle
                    .update(cx, |_, window, _| {
                        window.refresh();
                        let img = window.render_to_image().map_err(|e| e.to_string())?;
                        let scale = window.scale_factor().round().max(1.0) as u32;
                        save_scaled_png(&PathBuf::from(&out_path), img.width(), img.height(), img.as_raw(), scale)
                    })
                    .map_err(|e| e.to_string())?
            });
            if let Err(why) = res {
                eprintln!("turnout: capture failed: {why}");
                std::process::exit(1);
            }
            cx.update(|cx| cx.quit());
            return;
        }
        if let Some((manifest_path, out_dir)) = batch {
            let text = match std::fs::read_to_string(&manifest_path) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("turnout: cannot read {manifest_path}: {e}");
                    std::process::exit(1);
                }
            };
            let frames = match parse_frames_manifest(&text) {
                Ok(f) => f,
                Err(why) => {
                    eprintln!("turnout: invalid frames manifest: {why}");
                    std::process::exit(1);
                }
            };
            let out_base = PathBuf::from(out_dir);
            for frame in frames {
                let _ = cx.update(|cx| {
                    handle.update(cx, |shell, window, cx| {
                        window.resize(size(px(frame.size.0), px(frame.size.1)));
                        shell.set_screen(frame.screen, cx);
                        window.refresh();
                    })
                });
                cx.background_executor().timer(Duration::from_millis(120)).await;
                let dest = out_base.join(format!("{}.png", frame.name));
                let res = cx.update(|cx| {
                    handle
                        .update(cx, |_, window, _| {
                            window.refresh();
                            let img = window.render_to_image().map_err(|e| e.to_string())?;
                            let scale = window.scale_factor().round().max(1.0) as u32;
                            save_scaled_png(&dest, img.width(), img.height(), img.as_raw(), scale)
                        })
                        .map_err(|e| e.to_string())?
                });
                match res {
                    Ok(()) => println!("captured {}", frame.name),
                    Err(why) => {
                        eprintln!("turnout: capture {} failed: {why}", frame.name);
                        std::process::exit(1);
                    }
                }
            }
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
}

#[cfg(not(feature = "capture"))]
fn schedule_captures(
    _open_task: gpui::Task<gpui::Result<gpui::WindowHandle<TurnoutShell>>>,
    _single: Option<String>,
    _batch: Option<(String, String)>,
    _cx: &mut App,
) {
    eprintln!("turnout: --capture / --capture-all require `--features capture`");
    std::process::exit(2);
}
