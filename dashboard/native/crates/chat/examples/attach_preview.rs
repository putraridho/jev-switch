//! Draws Chat's attachment pieces alone, at the design's sizes, to compare them with crops of
//! the canvas frames: `attach_preview --frame tray-wide|tray-compact|menu|drop|veil|sent
//! [--theme light|dark]`. The window is the crop's size: `tray-wide` and `tray-compact` are
//! the composer's inside in "Attachments · wide+" and "· compact", `menu` the panel in "Attach ·
//! Menu", `drop` the composer in "Attach · Dropping" (the composer's box 5 px in, with its 1 px border), `veil` the
//! conversation column there, `sent` the attachments under the prompt in "Attach · Sent".
//! `--add <path>` (repeatable) adds files to the tray after it opens, read in the background
//! as a drop's are.
#![allow(missing_docs)]

use std::rc::Rc;
use std::sync::Arc;

use flashboard_chat::domain::attachment::{Incoming, Bytes, Limits};
use flashboard_chat::infrastructure::attachments::{sample_sent, sample_tray, DiskReader};
use flashboard_chat::interface::attach::{attach_menu, drop_target, drop_veil, sent, AttachTray, MenuModel, SentModel, Thumb};
use gpui::{div, prelude::*, px, Bounds, Context, Entity, Window, WindowBounds, WindowOptions};
use waffle::{face, fonts, Mode, Waffle};

#[derive(Clone, Copy, PartialEq)]
enum Frame {
    TrayWide,
    TrayCompact,
    Menu,
    Drop,
    Veil,
    Sent,
}

impl Frame {
    fn parse(s: &str) -> Self {
        match s {
            "tray-compact" => Self::TrayCompact,
            "menu" => Self::Menu,
            "drop" => Self::Drop,
            "veil" => Self::Veil,
            "sent" => Self::Sent,
            _ => Self::TrayWide,
        }
    }

    fn size(self) -> (f32, f32) {
        match self {
            Self::TrayWide => (758.0, 128.0),
            Self::TrayCompact => (334.0, 256.0),
            Self::Menu => (340.0, 170.0),
            Self::Drop => (786.0, 130.0),
            Self::Veil => (872.0, 701.0),
            Self::Sent => (504.0, 124.0),
        }
    }
}

struct Preview {
    frame: Frame,
    t: Waffle,
    tray: Entity<AttachTray>,
}

impl Render for Preview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let t = &self.t;
        let body = match self.frame {
            Frame::TrayWide | Frame::TrayCompact => div().child(self.tray.clone()),
            Frame::Menu => attach_menu(&MenuModel { mac: true, ..MenuModel::new("jev-switch") }, Rc::new(|_, _, _| {}), t),
            Frame::Drop => div().pl(px(5.0)).pt(px(5.0)).child(div().relative().w(px(776.0)).h(px(120.0)).border_1().border_color(gpui::transparent_black()).child(drop_target(&Incoming { files: 3, size: Some(Bytes(4_100_000)) }, false, t))),
            Frame::Veil => div().relative().size_full().child(drop_veil(&Limits::DEFAULT, t)),
            Frame::Sent => sent(&SentModel::of(&sample_sent(), |_| Thumb::Sample), t),
        };
        div().size_full().bg(t.paper).text_color(t.ink).font_family(face::SANS).child(body)
    }
}

fn main() {
    let mut frame = Frame::TrayWide;
    let mut mode = Mode::Light;
    let mut added: Vec<std::path::PathBuf> = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let value = args.next().unwrap_or_default();
        match arg.as_str() {
            "--frame" => frame = Frame::parse(&value),
            "--theme" => mode = Mode::parse(&value).unwrap_or(Mode::Light),
            "--add" => added.push(value.into()),
            _ => {}
        }
    }
    let size = frame.size();
    gpui_platform::application().with_assets(waffle::icon::Assets).run(move |cx| {
        if fonts::load(cx).is_err() {
            cx.quit();
            return;
        }
        cx.set_text_rendering_mode(gpui::TextRenderingMode::Grayscale);
        let bounds = Bounds::centered(None, gpui::size(px(size.0), px(size.1)), cx);
        cx.open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), app_id: Some("attach-preview".to_owned()), ..Default::default() },
            move |_, cx| {
                cx.new(|cx| {
                    let tray = cx.new(|cx| {
                        let mut view = AttachTray::new(sample_tray(), Arc::new(DiskReader));
                        view.set_compact(frame == Frame::TrayCompact, cx);
                        view.set_theme(Some(mode), cx);
                        view.add_paths(&added, cx);
                        view
                    });
                    Preview { frame, t: Waffle::new(mode), tray }
                })
            },
        )
        .detach();
    });
}
