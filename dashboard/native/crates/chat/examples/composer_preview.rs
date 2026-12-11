//! Draws Chat's composer alone, 8 px in from the window's corner, to compare it with a crop of
//! the canvas: `composer_preview --state empty|draft|working|queued|starting [--toolbar
//! full|inline|wrap|menu] [--width 626] [--body 16] [--short] [--theme light|dark] [--draft
//! text] [--size WxH]`. The box is live: type, Shift-Enter, Enter.
#![allow(missing_docs)]

use flashboard_chat::domain::composer::Activity;
use flashboard_chat::domain::layout::Toolbar;
use flashboard_chat::interface::composer::{Composer, ComposerModel};
use gpui::{div, prelude::*, px, Bounds, Context, Entity, Focusable, Window, WindowBounds, WindowOptions};
use jev_usage_core::ipc::ProviderKey;
use waffle::{fonts, root_font, Mode, Waffle};

struct Preview {
    composer: Entity<Composer>,
    width: f32,
    t: Waffle,
}

impl Render for Preview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(self.t.paper)
            .font(root_font())
            .p(px(8.0))
            .child(div().w(px(self.width)).child(self.composer.clone()))
    }
}

struct Options {
    state: String,
    toolbar: Toolbar,
    width: f32,
    body: f32,
    short: bool,
    mode: Mode,
    draft: String,
    size: (f32, f32),
    focus: bool,
}

fn main() {
    let mut o = Options {
        state: "draft".to_owned(),
        toolbar: Toolbar::Inline,
        width: 626.0,
        body: 16.0,
        short: false,
        mode: Mode::Light,
        draft: "Now add the same toggle to the tray window.".to_owned(),
        size: (642.0, 118.0),
        focus: false,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--short" => o.short = true,
            "--focus" => o.focus = true,
            _ => {
                let value = args.next().unwrap_or_default();
                match arg.as_str() {
                    "--state" => o.state = value,
                    "--toolbar" => {
                        o.toolbar = match value.as_str() {
                            "full" => Toolbar::Full,
                            "wrap" => Toolbar::Wrap,
                            "menu" => Toolbar::Menu,
                            _ => Toolbar::Inline,
                        }
                    }
                    "--width" => o.width = value.parse().unwrap_or(o.width),
                    "--body" => o.body = value.parse().unwrap_or(o.body),
                    "--theme" => o.mode = Mode::parse(&value).unwrap_or(Mode::Light),
                    "--draft" => o.draft = value,
                    "--size" => {
                        if let Some((w, h)) = value.split_once('x') {
                            o.size = (w.parse().unwrap_or(o.size.0), h.parse().unwrap_or(o.size.1));
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    let (activity, draft) = match o.state.as_str() {
        "empty" => (Activity::Ready, ""),
        "working" => (Activity::Working(ProviderKey::Codex), ""),
        "queued" => (Activity::Working(ProviderKey::Claude), o.draft.as_str()),
        "starting" => (Activity::Starting, ""),
        _ => (Activity::Ready, o.draft.as_str()),
    };
    let draft = draft.to_owned();
    let model = ComposerModel { activity, toolbar: o.toolbar, short: o.short, body: o.body, ..ComposerModel::default() };
    let (size, width, mode, focus) = (o.size, o.width, o.mode, o.focus);
    gpui_platform::application().with_assets(waffle::icon::Assets).run(move |cx| {
        if fonts::load(cx).is_err() {
            cx.quit();
            return;
        }
        cx.set_text_rendering_mode(gpui::TextRenderingMode::Grayscale);
        waffle::field::bind_keys(cx);
        let bounds = Bounds::centered(None, gpui::size(px(size.0), px(size.1)), cx);
        cx.open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), app_id: Some("composer-preview".to_owned()), ..Default::default() },
            move |window, cx| {
                let composer = cx.new(|cx| Composer::new(model, Some(mode), window, cx));
                composer.update(cx, |c, cx| c.set_draft(&draft, window, cx));
                if focus {
                    let handle = composer.focus_handle(cx);
                    window.focus(&handle, cx);
                }
                cx.new(|_| Preview { composer, width, t: Waffle::new(mode) })
            },
        )
        .detach();
    });
}
