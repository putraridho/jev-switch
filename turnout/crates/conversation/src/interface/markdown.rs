//! GPUI `StyledText` rendering for Markdown blocks in live Turnout assistant replies.

use gpui::{
    div, font, prelude::*, px, AnimationExt, AnyElement, App, ClipboardItem, Div, FontStyle, FontWeight, Hsla,
    MouseButton, SharedString, StyledText, TextRun, UnderlineStyle, Window,
};
use turnout_kit::interface::parts::{enter_animation, turnout_icon};
use turnout_kit::{IconName, Palette, MONO, SANS};

use crate::domain::markdown::{MarkdownBlock, RichSpan};

/// Renders parsed Markdown blocks at default `13 px` body size.
pub fn render_markdown_blocks(blocks: &[MarkdownBlock], streaming: bool, p: &Palette) -> Div {
    render_markdown_blocks_sized(
        blocks,
        streaming,
        13.0,
        None,
        |_, text, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        },
        p,
    )
}

/// Renders parsed Markdown blocks at `body_px` with interactive copy feedback on code blocks.
pub fn render_markdown_blocks_sized<F>(
    blocks: &[MarkdownBlock],
    streaming: bool,
    body_px: f32,
    copied_key: Option<&str>,
    on_copy: F,
    p: &Palette,
) -> Div
where
    F: Fn(SharedString, String, &mut Window, &mut App) + Clone + 'static,
{
    render_markdown_blocks_keyed(blocks, streaming, body_px, copied_key, None, on_copy, p)
}

/// Renders parsed Markdown blocks at `body_px` with optional per-block entrance animations keyed by `turn_key`.
pub fn render_markdown_blocks_keyed<F>(
    blocks: &[MarkdownBlock],
    streaming: bool,
    body_px: f32,
    copied_key: Option<&str>,
    turn_key: Option<&str>,
    on_copy: F,
    p: &Palette,
) -> Div
where
    F: Fn(SharedString, String, &mut Window, &mut App) + Clone + 'static,
{
    let mut col = div().w_full().min_w_0().flex().flex_col().gap(px(10.0));
    let last_idx = blocks.len().saturating_sub(1);
    let line_h = (body_px * 1.6).round();

    for (idx, block) in blocks.iter().enumerate() {
        let show_cursor = streaming && idx == last_idx;
        let el: AnyElement = match block {
            MarkdownBlock::Heading { level, spans } => {
                let (size, top_pad) = match level {
                    1 => (body_px + 5.0, 6.0),
                    2 => (body_px + 3.0, 4.0),
                    _ => (body_px + 1.0, 2.0),
                };
                div()
                    .w_full()
                    .min_w_0()
                    .pt(px(top_pad))
                    .text_size(px(size))
                    .line_height(px(size + 7.0))
                    .text_color(p.text)
                    .child(render_spans(spans, size, FontWeight::SEMIBOLD, p.text, show_cursor, p))
                    .into_any_element()
            }
            MarkdownBlock::Paragraph(spans) => div()
                .w_full()
                .min_w_0()
                .text_size(px(body_px))
                .line_height(px(line_h))
                .text_color(p.text)
                .child(render_spans(spans, body_px, FontWeight::NORMAL, p.text, show_cursor, p))
                .into_any_element(),
            MarkdownBlock::ListItem { marker, depth, spans } => {
                let indent = f32::from(*depth) * 16.0;
                let bullet = marker.clone().unwrap_or_else(|| "•".to_owned());
                div()
                    .w_full()
                    .min_w_0()
                    .pl(px(indent))
                    .flex()
                    .items_start()
                    .gap(px(8.0))
                    .text_size(px(body_px))
                    .line_height(px(line_h))
                    .child(
                        div()
                            .w(px(16.0))
                            .flex_none()
                            .text_color(p.muted)
                            .font_weight(FontWeight::MEDIUM)
                            .child(SharedString::from(bullet)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(p.text)
                            .child(render_spans(spans, body_px, FontWeight::NORMAL, p.text, show_cursor, p)),
                    )
                    .into_any_element()
            }
            MarkdownBlock::Quote(spans) => div()
                .w_full()
                .min_w_0()
                .pl(px(12.0))
                .border_l_2()
                .border_color(p.line_strong)
                .text_size(px(body_px))
                .line_height(px(line_h))
                .text_color(p.text2)
                .child(render_spans(spans, body_px, FontWeight::NORMAL, p.text2, show_cursor, p))
                .into_any_element(),
            MarkdownBlock::CodeBlock { lang, code } => {
                let code_to_copy = code.clone();
                let copy_id = code_copy_element_id(turn_key, idx, code.len());
                let is_copied = copied_key == Some(copy_id.as_ref());
                let hover_bg = p.text.opacity(0.08);
                let cb = on_copy.clone();
                let key_for_cb = copy_id.clone();
                let copy_btn = div()
                    .id(copy_id)
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(5.0))
                    .hover(move |s| s.bg(hover_bg))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .text_size(px(11.0))
                    .text_color(if is_copied { p.text } else { p.muted })
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        cx.stop_propagation();
                        cb(key_for_cb.clone(), code_to_copy.clone(), window, cx);
                    })
                    .child(turnout_icon(
                        if is_copied { IconName::Done } else { IconName::Copy },
                        11.0,
                        if is_copied { p.text } else { p.muted },
                    ))
                    .child(if is_copied { "Copied" } else { "Copy" });
                let header = div()
                    .px(px(12.0))
                    .py(px(5.0))
                    .border_b_1()
                    .border_color(p.line)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .font_family(MONO)
                            .text_size(px(11.0))
                            .text_color(p.muted)
                            .child(if lang.is_empty() {
                                SharedString::from("code")
                            } else {
                                SharedString::from(lang.clone())
                            }),
                    )
                    .child(copy_btn);
                let code_px = (body_px - 1.0).max(11.0);
                let mut code_col = div()
                    .w_full()
                    .min_w_0()
                    .py(px(10.0))
                    .px(px(14.0))
                    .font_family(MONO)
                    .text_size(px(code_px))
                    .line_height(px((code_px * 1.55).round()))
                    .text_color(p.text)
                    .flex()
                    .flex_col();
                for line in code.lines() {
                    let shown = if line.is_empty() { " " } else { line };
                    code_col = code_col.child(div().w_full().min_w_0().child(SharedString::from(shown.to_owned())));
                }
                div()
                    .w_full()
                    .min_w_0()
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.well)
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(header)
                    .child(code_col)
                    .into_any_element()
            }
            MarkdownBlock::Rule => div().w_full().h(px(1.0)).my(px(4.0)).bg(p.line).into_any_element(),
        };
        let el = if let Some(key) = turn_key {
            let anim_id = SharedString::from(format!("{key}-md-{idx}"));
            div()
                .w_full()
                .min_w_0()
                .child(el)
                .with_animation(anim_id, enter_animation(), |wrap, t| {
                    wrap.opacity(t).relative().top(px(4.0 * (1.0 - t)))
                })
                .into_any_element()
        } else {
            el
        };
        col = col.child(el);
    }
    col
}

fn render_spans(
    spans: &[RichSpan],
    text_px: f32,
    base_weight: FontWeight,
    base_color: Hsla,
    streaming: bool,
    p: &Palette,
) -> AnyElement {
    if !spans.iter().any(|s| s.code && !s.text.is_empty()) {
        return styled_spans(spans, base_weight, base_color, streaming, p).into_any_element();
    }

    let code_px = (text_px - 1.0).max(11.0);
    let code_lh = (code_px * 1.45).round();
    let mut row = div().w_full().min_w_0().flex().flex_wrap().items_center();

    for span in spans {
        if span.text.is_empty() {
            continue;
        }
        if span.code {
            row = row.child(
                div()
                    .py(px(1.0))
                    .px(px(5.0))
                    .rounded(px(4.0))
                    .bg(p.raised)
                    .font_family(MONO)
                    .text_size(px(code_px))
                    .line_height(px(code_lh))
                    .text_color(p.text)
                    .child(SharedString::from(span.text.clone())),
            );
        } else {
            let mut f = font(SANS);
            f.weight = if span.bold { FontWeight::BOLD } else { base_weight };
            if span.italic {
                f.style = FontStyle::Italic;
            }
            let color = if span.link.is_some() { p.text } else { base_color };
            let underline = span.link.as_ref().map(|_| UnderlineStyle {
                thickness: px(1.0),
                color: Some(p.text2),
                wavy: false,
            });
            for word in span.text.split_inclusive(' ') {
                let run = TextRun {
                    len: word.len(),
                    font: f.clone(),
                    color,
                    background_color: None,
                    underline,
                    strikethrough: None,
                };
                row = row.child(StyledText::new(SharedString::from(word.to_owned())).with_runs(vec![run]));
            }
        }
    }

    if streaming {
        row = row.child(div().ml(px(3.0)).w(px(7.0)).h(px(14.0)).rounded(px(1.0)).bg(p.text2));
    }

    row.into_any_element()
}

fn styled_spans(
    spans: &[RichSpan],
    base_weight: FontWeight,
    base_color: Hsla,
    streaming: bool,
    p: &Palette,
) -> StyledText {
    let mut text = String::new();
    let mut runs = Vec::with_capacity(spans.len() + 1);

    for span in spans {
        if span.text.is_empty() {
            continue;
        }
        let start = text.len();
        text.push_str(&span.text);
        let len = text.len() - start;
        let mut f = if span.code { font(MONO) } else { font(SANS) };
        if span.bold {
            f.weight = FontWeight::BOLD;
        } else {
            f.weight = base_weight;
        }
        if span.italic {
            f.style = FontStyle::Italic;
        }
        let color = if span.link.is_some() { p.text } else { base_color };
        runs.push(TextRun {
            len,
            font: f,
            color,
            background_color: span.code.then_some(p.hover),
            underline: span.link.as_ref().map(|_| UnderlineStyle {
                thickness: px(1.0),
                color: Some(p.text2),
                wavy: false,
            }),
            strikethrough: None,
        });
    }

    if streaming {
        let start = text.len();
        text.push_str(" ▍");
        runs.push(TextRun {
            len: text.len() - start,
            font: font(MONO),
            color: p.text2,
            background_color: None,
            underline: None,
            strikethrough: None,
        });
    }

    if text.is_empty() {
        text.push(' ');
        runs.push(TextRun {
            len: 1,
            font: font(SANS),
            color: base_color,
            background_color: None,
            underline: None,
            strikethrough: None,
        });
    }

    StyledText::new(SharedString::from(text)).with_runs(runs)
}

fn code_copy_element_id(turn_key: Option<&str>, idx: usize, code_len: usize) -> SharedString {
    match turn_key {
        Some(tk) => SharedString::from(format!("{tk}-code-copy-{idx}-{code_len}")),
        None => SharedString::from(format!("code-copy-{idx}-{code_len}")),
    }
}

#[cfg(test)]
mod tests {
    use super::code_copy_element_id;

    #[test]
    fn code_copy_ids_do_not_collide_across_turns() {
        let first = code_copy_element_id(Some("c1-turn-0"), 1, 42);
        let second = code_copy_element_id(Some("c1-turn-1"), 1, 42);
        assert_ne!(first, second);
    }
}
