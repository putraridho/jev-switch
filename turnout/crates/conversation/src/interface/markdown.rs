//! GPUI `StyledText` rendering for Markdown blocks in live Turnout assistant replies.

use gpui::{
    div, font, prelude::*, px, AnyElement, Div, FontStyle, FontWeight, Hsla, SharedString, StyledText, TextRun,
    UnderlineStyle,
};
use turnout_kit::{Palette, MONO, SANS};

use crate::domain::markdown::{MarkdownBlock, RichSpan};

/// Renders parsed Markdown blocks with proper line breaks, headings, lists, code blocks, and inline styles.
pub fn render_markdown_blocks(blocks: &[MarkdownBlock], streaming: bool, p: &Palette) -> Div {
    let mut col = div().w_full().min_w_0().flex().flex_col().gap(px(10.0));
    let last_idx = blocks.len().saturating_sub(1);

    for (idx, block) in blocks.iter().enumerate() {
        let show_cursor = streaming && idx == last_idx;
        let el: AnyElement = match block {
            MarkdownBlock::Heading { level, spans } => {
                let (size, top_pad) = match level {
                    1 => (18.0, 6.0),
                    2 => (16.0, 4.0),
                    _ => (14.0, 2.0),
                };
                div()
                    .w_full()
                    .min_w_0()
                    .pt(px(top_pad))
                    .text_size(px(size))
                    .line_height(px(size + 7.0))
                    .text_color(p.text)
                    .child(styled_spans(spans, FontWeight::SEMIBOLD, p.text, show_cursor, p))
                    .into_any_element()
            }
            MarkdownBlock::Paragraph(spans) => div()
                .w_full()
                .min_w_0()
                .text_size(px(13.0))
                .line_height(px(21.0))
                .text_color(p.text)
                .child(styled_spans(spans, FontWeight::NORMAL, p.text, show_cursor, p))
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
                    .text_size(px(13.0))
                    .line_height(px(21.0))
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
                            .child(styled_spans(spans, FontWeight::NORMAL, p.text, show_cursor, p)),
                    )
                    .into_any_element()
            }
            MarkdownBlock::Quote(spans) => div()
                .w_full()
                .min_w_0()
                .pl(px(12.0))
                .border_l_2()
                .border_color(p.line_strong)
                .text_size(px(13.0))
                .line_height(px(21.0))
                .text_color(p.text2)
                .child(styled_spans(spans, FontWeight::NORMAL, p.text2, show_cursor, p))
                .into_any_element(),
            MarkdownBlock::CodeBlock { lang, code } => {
                let mut card = div()
                    .w_full()
                    .min_w_0()
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.well)
                    .overflow_hidden()
                    .flex()
                    .flex_col();
                if !lang.is_empty() {
                    card = card.child(
                        div()
                            .px(px(12.0))
                            .py(px(6.0))
                            .border_b_1()
                            .border_color(p.line)
                            .font_family(MONO)
                            .text_size(px(11.0))
                            .text_color(p.muted)
                            .child(SharedString::from(lang.clone())),
                    );
                }
                let mut code_col = div()
                    .w_full()
                    .min_w_0()
                    .py(px(8.0))
                    .px(px(12.0))
                    .font_family(MONO)
                    .text_size(px(12.0))
                    .line_height(px(18.0))
                    .text_color(p.text)
                    .flex()
                    .flex_col();
                for line in code.lines() {
                    let shown = if line.is_empty() { " " } else { line };
                    code_col = code_col.child(div().w_full().min_w_0().child(SharedString::from(shown.to_owned())));
                }
                card.child(code_col).into_any_element()
            }
            MarkdownBlock::Rule => div().w_full().h(px(1.0)).my(px(4.0)).bg(p.line).into_any_element(),
        };
        col = col.child(el);
    }
    col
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
        if span.code {
            text.push(' ');
            text.push_str(&span.text);
            text.push(' ');
        } else {
            text.push_str(&span.text);
        }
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
            background_color: span.code.then_some(p.raised),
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
