//! Full-window interactive attachment preview lightbox (`3.2 · Attachment preview`).

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

use gpui::{div, img, point, prelude::*, px, AnyElement, ClipboardItem, Context, FontWeight, MouseButton, ObjectFit, ScrollHandle, SharedString};
use jev_chat_core::ipc::{ChatAttachment, ChatAttachmentKind};
use turnout_conversation::domain::{attach_kind_for_name, format_attachment_size, AttachKind};
use turnout_kit::interface::parts::{button, icon_button, kbd, turnout_icon, vertical_scrollbar};
use turnout_kit::{ButtonVariant, IconName, Palette, MONO, SANS};

use crate::interface::TurnoutShell;

const MAX_TEXT_PREVIEW_BYTES: usize = 128 * 1024;
const MAX_TEXT_PREVIEW_LINES: usize = 2_000;

/// Active state of the full-window attachment preview lightbox.
#[derive(Clone, Debug)]
pub struct LiveAttachmentPreview {
    /// All attachments in this group (staged composer attachments or a sent message's attachments).
    pub items: Vec<ChatAttachment>,
    /// Currently displayed index into `items`.
    pub index: usize,
    /// Context note shown in the header meta (e.g. `"ready to send"` or `"sent at 4:38 PM"`).
    pub context: String,
    /// Scroll handle for text, code, log, or folder previews.
    pub text_scroll: ScrollHandle,
}

impl LiveAttachmentPreview {
    /// Creates a preview lightbox opened at `index` (clamped to `items`).
    pub fn new(items: Vec<ChatAttachment>, index: usize, context: impl Into<String>) -> Self {
        let clamped = index.min(items.len().saturating_sub(1));
        Self {
            items,
            index: clamped,
            context: context.into(),
            text_scroll: ScrollHandle::new(),
        }
    }

    /// Moves to the previous attachment if possible, resetting the text scroll position.
    pub fn prev(&mut self) -> bool {
        if self.index > 0 {
            self.index -= 1;
            self.text_scroll.set_offset(point(px(0.0), px(0.0)));
            true
        } else {
            false
        }
    }

    /// Moves to the next attachment if possible, resetting the text scroll position.
    pub fn next(&mut self) -> bool {
        if self.index + 1 < self.items.len() {
            self.index += 1;
            self.text_scroll.set_offset(point(px(0.0), px(0.0)));
            true
        } else {
            false
        }
    }

    /// Jumps directly to attachment `idx` if in bounds, resetting the text scroll position.
    pub fn select(&mut self, idx: usize) {
        if idx < self.items.len() && idx != self.index {
            self.index = idx;
            self.text_scroll.set_offset(point(px(0.0), px(0.0)));
        }
    }
}

fn classify_attachment(item: &ChatAttachment) -> AttachKind {
    let is_folder = item.kind == ChatAttachmentKind::File && item.bytes == 0 && Path::new(&item.path).is_dir();
    attach_kind_for_name(
        &item.name,
        item.kind == ChatAttachmentKind::Image,
        item.kind == ChatAttachmentKind::Text,
        is_folder,
    )
}

fn read_text_preview(path: &str) -> Result<(Vec<String>, bool), String> {
    let mut file = File::open(path).map_err(|e| format!("Couldn't read this file: {e}"))?;
    let mut buf = Vec::new();
    file.by_ref()
        .take((MAX_TEXT_PREVIEW_BYTES + 1) as u64)
        .read_to_end(&mut buf)
        .map_err(|e| format!("Couldn't read this file: {e}"))?;
    let mut truncated = buf.len() > MAX_TEXT_PREVIEW_BYTES;
    if truncated {
        buf.truncate(MAX_TEXT_PREVIEW_BYTES);
    }
    let text = String::from_utf8_lossy(&buf);
    let mut lines: Vec<String> = text.lines().take(MAX_TEXT_PREVIEW_LINES + 1).map(str::to_owned).collect();
    if lines.len() > MAX_TEXT_PREVIEW_LINES {
        lines.truncate(MAX_TEXT_PREVIEW_LINES);
        truncated = true;
    }
    Ok((lines, truncated))
}

fn read_folder_entries(path: &str) -> Result<Vec<(String, bool)>, String> {
    let rd = std::fs::read_dir(path).map_err(|e| format!("Couldn't read folder: {e}"))?;
    let mut entries: Vec<(String, bool)> = rd
        .filter_map(Result::ok)
        .take(200)
        .map(|e| {
            let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
            let name = e.file_name().to_string_lossy().into_owned();
            (name, is_dir)
        })
        .collect();
    entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    Ok(entries)
}

fn reveal_in_finder(path: &str) {
    if path.is_empty() {
        return;
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").args(["-R", path]).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let target = Path::new(path).parent().unwrap_or_else(|| Path::new(path));
        let _ = Command::new("xdg-open").arg(target).spawn();
    }
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("explorer").arg(format!("/select,{path}")).spawn();
    }
}

fn thumb_short_label(name: &str) -> String {
    let base = Path::new(name)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(name);
    if base.chars().count() <= 9 {
        return base.to_owned();
    }
    if let Some(ext) = Path::new(base).extension().and_then(|s| s.to_str()) {
        if !ext.is_empty() && ext.len() <= 6 {
            return format!(".{ext}");
        }
    }
    let prefix: String = base.chars().take(8).collect();
    format!("{prefix}…")
}

impl TurnoutShell {
    pub(super) fn render_live_attachment_preview(
        &self,
        preview: &LiveAttachmentPreview,
        width: f32,
        height: f32,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(item) = preview.items.get(preview.index) else {
            return div().into_any_element();
        };
        let kind = classify_attachment(item);
        let total = preview.items.len();
        let has_prev = preview.index > 0;
        let has_next = preview.index + 1 < total;

        let mut meta_parts: Vec<String> = Vec::new();
        if item.bytes > 0 {
            meta_parts.push(format_attachment_size(item.bytes));
        } else if let Some(lines) = item.lines {
            meta_parts.push(format!("{lines} lines"));
        }
        if total > 1 {
            meta_parts.push(format!("{} of {}", preview.index + 1, total));
        }
        if !preview.context.is_empty() {
            meta_parts.push(preview.context.clone());
        }
        let meta = meta_parts.join(" · ");

        let copy_path = item.path.clone();
        let copy_is_text = matches!(
            kind,
            AttachKind::Code | AttachKind::Log | AttachKind::Paste | AttachKind::Mention | AttachKind::File
        );
        let finder_path = item.path.clone();
        let hover_bg = p.text.opacity(0.10);

        let header = div()
            .h(px(52.0))
            .pl(px(20.0))
            .pr(px(12.0))
            .bg(p.bg)
            .border_b_1()
            .border_color(p.line)
            .flex()
            .items_center()
            .gap(px(12.0))
            .flex_none()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(turnout_icon(kind.icon(), 13.0, p.text2))
            .child(
                div()
                    .text_size(px(13.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.text)
                    .truncate()
                    .child(SharedString::from(item.name.clone())),
            )
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(p.muted)
                    .whitespace_nowrap()
                    .child(SharedString::from(meta)),
            )
            .child(div().flex_1())
            .child(
                button("Copy", ButtonVariant::Secondary, Some(IconName::Copy), None, p)
                    .id("preview-copy")
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover_bg))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            let text = if copy_is_text {
                                std::fs::read_to_string(&copy_path).unwrap_or_else(|_| copy_path.clone())
                            } else {
                                copy_path.clone()
                            };
                            cx.write_to_clipboard(ClipboardItem::new_string(text));
                            this.show_toast("Copied to clipboard", cx);
                        }),
                    ),
            )
            .child(
                button("Open in Finder", ButtonVariant::Secondary, Some(IconName::Open), None, p)
                    .id("preview-finder")
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover_bg))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |_, _, _, cx| {
                            cx.stop_propagation();
                            reveal_in_finder(&finder_path);
                        }),
                    ),
            )
            .child(
                div()
                    .id("preview-close")
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(2.0))
                    .rounded(px(8.0))
                    .pr(px(4.0))
                    .hover(move |s| s.bg(hover_bg))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            if let Some(l) = &mut this.live {
                                l.attachment_preview = None;
                                cx.notify();
                            }
                        }),
                    )
                    .child(icon_button(IconName::Close, false, None, p))
                    .child(kbd("Esc", false, p)),
            );

        let max_w = (width - 220.0).clamp(320.0, 960.0);
        let max_h = (height - 230.0).clamp(240.0, 620.0);

        let content: AnyElement = match kind {
            AttachKind::Image if !item.path.is_empty() && Path::new(&item.path).is_file() => div()
                .max_w(px(max_w))
                .max_h(px(max_h))
                .rounded(px(8.0))
                .border_1()
                .border_color(p.line_strong)
                .bg(p.chrome)
                .overflow_hidden()
                .flex()
                .items_center()
                .justify_center()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    img(PathBuf::from(&item.path))
                        .max_w(px(max_w))
                        .max_h(px(max_h))
                        .object_fit(ObjectFit::Contain),
                )
                .into_any_element(),
            AttachKind::Folder if !item.path.is_empty() => {
                let mut body = div()
                    .id("preview-folder-scroll")
                    .w(px(max_w.min(720.0)))
                    .max_h(px(max_h))
                    .overflow_y_scroll()
                    .track_scroll(&preview.text_scroll)
                    .py(px(14.0))
                    .px(px(18.0))
                    .flex()
                    .flex_col()
                    .gap(px(4.0));
                match read_folder_entries(&item.path) {
                    Ok(entries) if entries.is_empty() => {
                        body = body.child(div().text_size(px(13.0)).text_color(p.muted).child("Empty folder"));
                    }
                    Ok(entries) => {
                        for (name, is_dir) in entries {
                            body = body.child(
                                div()
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .py(px(2.0))
                                    .font_family(MONO)
                                    .text_size(px(12.5))
                                    .text_color(if is_dir { p.text } else { p.text2 })
                                    .child(turnout_icon(
                                        if is_dir { IconName::Folder } else { IconName::File },
                                        12.0,
                                        p.muted,
                                    ))
                                    .child(SharedString::from(if is_dir { format!("{name}/") } else { name })),
                            );
                        }
                    }
                    Err(err) => {
                        body = body.child(div().text_size(px(13.0)).text_color(p.failed).child(SharedString::from(err)));
                    }
                }
                div()
                    .relative()
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(p.line_strong)
                    .bg(p.chrome)
                    .overflow_hidden()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(body)
                    .child(vertical_scrollbar(&preview.text_scroll, p))
                    .into_any_element()
            }
            AttachKind::Code | AttachKind::Log | AttachKind::Paste | AttachKind::Mention | AttachKind::File
                if !item.path.is_empty() && Path::new(&item.path).is_file() =>
            {
                let mut body = div()
                    .id("preview-text-scroll")
                    .w(px(max_w.min(860.0)))
                    .max_h(px(max_h))
                    .overflow_y_scroll()
                    .track_scroll(&preview.text_scroll)
                    .py(px(18.0))
                    .px(px(20.0))
                    .pr(px(24.0))
                    .flex()
                    .flex_col()
                    .gap(px(2.0));
                match read_text_preview(&item.path) {
                    Ok((lines, truncated)) => {
                        for (idx, line) in lines.into_iter().enumerate() {
                            body = body.child(
                                div()
                                    .flex_none()
                                    .w_full()
                                    .min_w_0()
                                    .flex()
                                    .items_start()
                                    .gap(px(14.0))
                                    .font_family(MONO)
                                    .text_size(px(12.0))
                                    .line_height(px(19.0))
                                    .child(
                                        div()
                                            .w(px(36.0))
                                            .flex_none()
                                            .text_right()
                                            .text_color(p.faint)
                                            .child(format!("{}", idx + 1)),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_color(p.text)
                                            .child(SharedString::from(line)),
                                    ),
                            );
                        }
                        if truncated {
                            body = body.child(
                                div()
                                    .flex_none()
                                    .pt(px(10.0))
                                    .text_size(px(12.0))
                                    .text_color(p.muted)
                                    .child("Preview truncated — open in Finder to view the full file."),
                            );
                        }
                    }
                    Err(err) => {
                        body = body.child(div().text_size(px(13.0)).text_color(p.failed).child(SharedString::from(err)));
                    }
                }
                div()
                    .relative()
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(p.line_strong)
                    .bg(p.chrome)
                    .overflow_hidden()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(body)
                    .child(vertical_scrollbar(&preview.text_scroll, p))
                    .into_any_element()
            }
            _ => {
                let open_path = item.path.clone();
                div()
                    .w(px(420.0))
                    .py(px(36.0))
                    .px(px(28.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(p.line_strong)
                    .bg(p.chrome)
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(12.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .size(px(48.0))
                            .rounded(px(10.0))
                            .bg(p.raised)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(turnout_icon(kind.icon(), 20.0, p.text2)),
                    )
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.text)
                            .child(SharedString::from(item.name.clone())),
                    )
                    .children((item.bytes > 0).then(|| {
                        div()
                            .text_size(px(12.0))
                            .text_color(p.muted)
                            .child(SharedString::from(format_attachment_size(item.bytes)))
                    }))
                    .child(
                        button("Open in Finder", ButtonVariant::Secondary, Some(IconName::Open), None, p)
                            .id("preview-fallback-finder")
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |_, _, _, cx| {
                                    cx.stop_propagation();
                                    reveal_in_finder(&open_path);
                                }),
                            ),
                    )
                    .into_any_element()
            }
        };

        let prev_btn = div()
            .id("preview-prev")
            .size(px(36.0))
            .rounded(px(18.0))
            .border_1()
            .border_color(p.line_strong)
            .flex()
            .items_center()
            .justify_center()
            .flex_none()
            .opacity(if has_prev { 1.0 } else { 0.35 })
            .when(has_prev, |el| {
                el.cursor_pointer()
                    .hover(move |s| s.bg(hover_bg))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            if let Some(l) = &mut this.live {
                                if let Some(prev) = &mut l.attachment_preview {
                                    prev.prev();
                                    cx.notify();
                                }
                            }
                        }),
                    )
            })
            .child(turnout_icon(IconName::ChevronLeft, 13.0, p.text));

        let next_btn = div()
            .id("preview-next")
            .size(px(36.0))
            .rounded(px(18.0))
            .border_1()
            .border_color(p.line_strong)
            .flex()
            .items_center()
            .justify_center()
            .flex_none()
            .opacity(if has_next { 1.0 } else { 0.35 })
            .when(has_next, |el| {
                el.cursor_pointer()
                    .hover(move |s| s.bg(hover_bg))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            if let Some(l) = &mut this.live {
                                if let Some(prev) = &mut l.attachment_preview {
                                    prev.next();
                                    cx.notify();
                                }
                            }
                        }),
                    )
            })
            .child(turnout_icon(IconName::ChevronRight, 13.0, p.text));

        let mut strip = div()
            .flex()
            .justify_center()
            .gap(px(8.0))
            .pb(px(24.0))
            .px(px(24.0))
            .flex_none()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        if total > 1 {
            for (idx, att) in preview.items.iter().enumerate() {
                let att_kind = classify_attachment(att);
                let selected = idx == preview.index;
                let mut thumb = div()
                    .id(SharedString::from(format!("preview-thumb-{idx}")))
                    .w(px(64.0))
                    .h(px(44.0))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(if selected { p.text } else { p.line_strong })
                    .bg(if att_kind == AttachKind::Image { p.chrome } else { p.surface })
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(2.0))
                    .flex_none()
                    .opacity(if selected { 1.0 } else { 0.75 })
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            if let Some(l) = &mut this.live {
                                if let Some(prev) = &mut l.attachment_preview {
                                    prev.select(idx);
                                    cx.notify();
                                }
                            }
                        }),
                    );
                if att_kind == AttachKind::Image && !att.path.is_empty() && Path::new(&att.path).is_file() {
                    thumb = thumb.child(img(PathBuf::from(&att.path)).size_full().object_fit(ObjectFit::Cover));
                } else {
                    thumb = thumb
                        .px(px(4.0))
                        .child(turnout_icon(att_kind.icon(), 13.0, p.text2))
                        .child(
                            div()
                                .font_family(MONO)
                                .text_size(px(11.0))
                                .line_height(px(14.0))
                                .text_color(p.text2)
                                .truncate()
                                .child(SharedString::from(thumb_short_label(&att.name))),
                        );
                }
                strip = strip.child(thumb);
            }
        }

        div()
            .id("live-attachment-preview")
            .absolute()
            .top(px(44.0))
            .left_0()
            .right_0()
            .bottom_0()
            .flex()
            .flex_col()
            .bg(Palette::rgba_hex(0x0E0E10, 0.90))
            .font_family(SANS)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(l) = &mut this.live {
                        l.attachment_preview = None;
                        cx.notify();
                    }
                }),
            )
            .child(header)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(28.0))
                    .px(px(24.0))
                    .child(prev_btn)
                    .child(content)
                    .child(next_btn),
            )
            .child(strip)
            .into_any_element()
    }
}
