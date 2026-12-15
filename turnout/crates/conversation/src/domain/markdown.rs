//! Pure Markdown block and inline span parser for live Turnout assistant replies.

/// Styled inline run inside a Markdown paragraph, heading, list item or quote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RichSpan {
    /// Display text (with Markdown syntax markers stripped).
    pub text: String,
    /// Bold (`**...**`).
    pub bold: bool,
    /// Italic (`*...*`).
    pub italic: bool,
    /// Inline monospace code (`` `...` ``).
    pub code: bool,
    /// Hyperlink target when parsed from `[label](url)`.
    pub link: Option<String>,
}

impl RichSpan {
    fn plain(text: String) -> Self {
        Self { text, bold: false, italic: false, code: false, link: None }
    }
}

/// One parsed Markdown block element in an assistant turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MarkdownBlock {
    /// ATX heading (`#`..`####`).
    Heading {
        /// Heading level (`1..=4`).
        level: u8,
        /// Inline spans.
        spans: Vec<RichSpan>,
    },
    /// Body paragraph.
    Paragraph(Vec<RichSpan>),
    /// Bullet or numbered list item.
    ListItem {
        /// `None` for bullet (`•`), `Some("1.")` for ordered items.
        marker: Option<String>,
        /// Nesting depth (`0`, `1`, `2`).
        depth: u8,
        /// Inline spans.
        spans: Vec<RichSpan>,
    },
    /// Blockquote (`> ...`).
    Quote(Vec<RichSpan>),
    /// Fenced code block (` ```lang ... ``` `).
    CodeBlock {
        /// Optional language tag.
        lang: String,
        /// Raw code lines joined by `\n`.
        code: String,
    },
    /// Horizontal divider (`---`).
    Rule,
}

/// Parses `source` Markdown into ordered [`MarkdownBlock`]s, stabilizing incomplete
/// trailing inline syntax (links, bold, italic, inline code) while streaming so raw
/// delimiters and URLs do not flash and reflow.
pub fn parse_streaming_markdown(source: &str) -> Vec<MarkdownBlock> {
    let stabilized = stabilize_streaming_markdown(source);
    parse_markdown(&stabilized)
}

/// Closes incomplete trailing inline Markdown constructs outside fenced code blocks.
pub fn stabilize_streaming_markdown(source: &str) -> String {
    if source.is_empty() {
        return String::new();
    }
    let mut in_fence = false;
    let mut last_line_start = 0;
    let mut offset = 0;
    for segment in source.split_inclusive('\n') {
        let line = segment.trim_end_matches(['\r', '\n']);
        if line.trim().starts_with("```") {
            in_fence = !in_fence;
        }
        last_line_start = offset;
        offset += segment.len();
    }
    if in_fence {
        return source.to_owned();
    }
    let tail = &source[last_line_start..];
    let mut out = source.to_owned();
    let suffix = trailing_inline_closures(tail);
    out.push_str(&suffix);
    out
}

fn trailing_inline_closures(tail: &str) -> String {
    let mut suffix = String::new();
    let mut in_code = false;
    let mut bold_open = false;
    let mut italic_open = false;
    let bytes = tail.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        let rest = &tail[i..];
        if rest.starts_with('`') {
            in_code = !in_code;
            i += 1;
            continue;
        }
        if !in_code {
            if rest.starts_with("**") {
                bold_open = !bold_open;
                i += 2;
                continue;
            }
            if rest.starts_with('*') {
                let prev_ok = i == 0 || bytes[i - 1].is_ascii_whitespace();
                let next_ok = bytes.get(i + 1).is_some_and(|b| !b.is_ascii_whitespace());
                if italic_open {
                    if !bytes[i - 1].is_ascii_whitespace() {
                        italic_open = false;
                    }
                } else if prev_ok && next_ok {
                    italic_open = true;
                }
                i += 1;
                continue;
            }
        }
        i += rest.chars().next().map_or(1, char::len_utf8);
    }

    if !in_code {
        if let Some(open_bracket) = tail.rfind('[') {
            let after_bracket = &tail[open_bracket + 1..];
            if let Some(mid) = after_bracket.find("](") {
                let label = &after_bracket[..mid];
                let url_part = &after_bracket[mid + 2..];
                if !label.is_empty()
                    && !label.contains('\n')
                    && !url_part.contains(')')
                    && !url_part.contains(' ')
                    && !url_part.contains('\n')
                {
                    if url_part.is_empty() {
                        suffix.push('#');
                    }
                    suffix.push(')');
                }
            }
        }
        if italic_open {
            suffix.push('*');
        }
        if bold_open {
            suffix.push_str("**");
        }
    } else {
        suffix.push('`');
    }

    suffix
}

/// Parses `source` Markdown into ordered [`MarkdownBlock`]s.
pub fn parse_markdown(source: &str) -> Vec<MarkdownBlock> {
    let mut blocks = Vec::new();
    let mut para_lines: Vec<String> = Vec::new();
    let mut in_fence = false;
    let mut fence_lang = String::new();
    let mut fence_lines: Vec<String> = Vec::new();

    let flush_para = |lines: &mut Vec<String>, out: &mut Vec<MarkdownBlock>| {
        if lines.is_empty() {
            return;
        }
        let joined = lines.join(" ");
        lines.clear();
        let trimmed = joined.trim();
        if !trimmed.is_empty() {
            out.push(MarkdownBlock::Paragraph(parse_inline(trimmed)));
        }
    };

    for raw_line in source.lines() {
        let line = raw_line.trim_end_matches('\r');
        let trimmed = line.trim();

        if in_fence {
            if trimmed.starts_with("```") {
                blocks.push(MarkdownBlock::CodeBlock {
                    lang: std::mem::take(&mut fence_lang),
                    code: fence_lines.join("\n"),
                });
                fence_lines.clear();
                in_fence = false;
            } else {
                fence_lines.push(line.to_owned());
            }
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("```") {
            flush_para(&mut para_lines, &mut blocks);
            in_fence = true;
            fence_lang = rest.trim().to_owned();
            fence_lines.clear();
            continue;
        }

        if trimmed.is_empty() {
            flush_para(&mut para_lines, &mut blocks);
            continue;
        }

        if is_rule(trimmed) {
            flush_para(&mut para_lines, &mut blocks);
            blocks.push(MarkdownBlock::Rule);
            continue;
        }

        if let Some((level, heading_text)) = parse_heading(trimmed) {
            flush_para(&mut para_lines, &mut blocks);
            blocks.push(MarkdownBlock::Heading {
                level,
                spans: parse_inline(heading_text),
            });
            continue;
        }

        if let Some(quote_text) = trimmed.strip_prefix("> ").or_else(|| (trimmed == ">").then_some("")) {
            flush_para(&mut para_lines, &mut blocks);
            if !quote_text.is_empty() {
                blocks.push(MarkdownBlock::Quote(parse_inline(quote_text)));
            }
            continue;
        }

        if let Some((depth, marker, body)) = parse_list_item(line) {
            flush_para(&mut para_lines, &mut blocks);
            blocks.push(MarkdownBlock::ListItem {
                marker,
                depth,
                spans: parse_inline(body),
            });
            continue;
        }

        para_lines.push(trimmed.to_owned());
    }

    if in_fence {
        blocks.push(MarkdownBlock::CodeBlock {
            lang: fence_lang,
            code: fence_lines.join("\n"),
        });
    } else {
        flush_para(&mut para_lines, &mut blocks);
    }

    blocks
}

fn is_rule(trimmed: &str) -> bool {
    let chars: Vec<char> = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
    if chars.len() < 3 {
        return false;
    }
    matches!(chars[0], '-' | '*' | '_') && chars.iter().all(|&c| c == chars[0])
}

fn parse_heading(trimmed: &str) -> Option<(u8, &str)> {
    let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let rest = trimmed.get(hashes..)?.strip_prefix(' ')?;
    let level = u8::try_from(hashes.min(4)).unwrap_or(4);
    Some((level, rest.trim()))
}

fn parse_list_item(line: &str) -> Option<(u8, Option<String>, &str)> {
    let leading_spaces = line.bytes().take_while(|&b| b == b' ').count();
    let depth = u8::try_from((leading_spaces / 2).min(3)).unwrap_or(0);
    let trimmed = &line[leading_spaces..];

    if let Some(rest) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")) {
        return Some((depth, None, rest.trim()));
    }

    let digits = trimmed.bytes().take_while(u8::is_ascii_digit).count();
    if digits > 0 {
        let after = &trimmed[digits..];
        if let Some(rest) = after.strip_prefix(". ").or_else(|| after.strip_prefix(") ")) {
            let num = format!("{}.", &trimmed[..digits]);
            return Some((depth, Some(num), rest.trim()));
        }
    }
    None
}

/// Parses inline Markdown (`**bold**`, `*italic*`, `` `code` ``, `[label](url)`) into [`RichSpan`]s.
pub fn parse_inline(input: &str) -> Vec<RichSpan> {
    let mut out = Vec::new();
    let mut buf = String::new();
    let bytes = input.as_bytes();
    let mut i = 0;

    let flush_buf = |buf: &mut String, out: &mut Vec<RichSpan>| {
        if !buf.is_empty() {
            out.push(RichSpan::plain(std::mem::take(buf)));
        }
    };

    while i < bytes.len() {
        let rest = &input[i..];

        if let Some(after_tick) = rest.strip_prefix('`') {
            if let Some(end) = after_tick.find('`') {
                flush_buf(&mut buf, &mut out);
                let code_text = &after_tick[..end];
                out.push(RichSpan {
                    text: code_text.to_owned(),
                    bold: false,
                    italic: false,
                    code: true,
                    link: None,
                });
                i += 1 + end + 1;
                continue;
            }
        }

        if let Some(after_bold) = rest.strip_prefix("**") {
            if let Some(end) = after_bold.find("**") {
                if end > 0 {
                    flush_buf(&mut buf, &mut out);
                    let inner = &after_bold[..end];
                    for mut span in parse_inline(inner) {
                        span.bold = true;
                        out.push(span);
                    }
                    i += 2 + end + 2;
                    continue;
                }
            }
        }

        if rest.starts_with('*') && !rest.starts_with("**") && !rest[1..].starts_with(' ') {
            if let Some(end) = rest[1..].find('*') {
                if end > 0 && !rest[1..1 + end].ends_with(' ') {
                    flush_buf(&mut buf, &mut out);
                    let inner = &rest[1..1 + end];
                    for mut span in parse_inline(inner) {
                        span.italic = true;
                        out.push(span);
                    }
                    i += 1 + end + 1;
                    continue;
                }
            }
        }

        if rest.starts_with('[') {
            if let Some((label, url, consumed)) = parse_markdown_link(rest) {
                flush_buf(&mut buf, &mut out);
                out.push(RichSpan {
                    text: label.to_owned(),
                    bold: false,
                    italic: false,
                    code: false,
                    link: Some(url.to_owned()),
                });
                i += consumed;
                continue;
            }
        }

        let ch = rest.chars().next().unwrap_or(' ');
        buf.push(ch);
        i += ch.len_utf8();
    }

    flush_buf(&mut buf, &mut out);
    if out.is_empty() {
        out.push(RichSpan::plain(String::new()));
    }
    out
}

fn parse_markdown_link(rest: &str) -> Option<(&str, &str, usize)> {
    let close_bracket = rest.find("](")?;
    let label = &rest[1..close_bracket];
    if label.is_empty() || label.contains('\n') {
        return None;
    }
    let after = &rest[close_bracket + 2..];
    let close_paren = after.find(')')?;
    let url = &after[..close_paren];
    if url.is_empty() || url.contains(' ') || url.contains('\n') {
        return None;
    }
    Some((label, url, close_bracket + 2 + close_paren + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_headings_lists_code_blocks_and_inline_links() {
        let src = "### Summary\n\nCleaned up **5** branches in [mod.rs](file:///tmp/mod.rs).\n\n- Removed `old_fn`\n- Kept `main`\n\n```rust\nfn main() {}\n```";
        let blocks = parse_markdown(src);
        assert_eq!(blocks.len(), 5);
        assert!(matches!(&blocks[0], MarkdownBlock::Heading { level: 3, .. }));
        assert!(matches!(&blocks[1], MarkdownBlock::Paragraph(spans) if spans.iter().any(|s| s.bold && s.text == "5") && spans.iter().any(|s| s.link.is_some() && s.text == "mod.rs")));
        assert!(matches!(&blocks[2], MarkdownBlock::ListItem { marker: None, .. }));
        assert!(matches!(&blocks[3], MarkdownBlock::ListItem { marker: None, .. }));
        assert!(matches!(&blocks[4], MarkdownBlock::CodeBlock { lang, code } if lang == "rust" && code == "fn main() {}"));
    }

    #[test]
    fn stabilizes_incomplete_streaming_links_bold_italic_and_code() {
        let partial_link = parse_streaming_markdown("Check [turns.rs](file:///Users/jitera/turns.rs");
        assert_eq!(partial_link.len(), 1);
        assert!(matches!(
            &partial_link[0],
            MarkdownBlock::Paragraph(spans)
                if spans.iter().any(|s| s.text == "turns.rs" && s.link.is_some())
        ));

        let empty_url_link = parse_streaming_markdown("See [notes.md](");
        assert!(matches!(
            &empty_url_link[0],
            MarkdownBlock::Paragraph(spans)
                if spans.iter().any(|s| s.text == "notes.md" && s.link.is_some())
        ));

        let partial_bold = parse_streaming_markdown("This is **important");
        assert!(matches!(
            &partial_bold[0],
            MarkdownBlock::Paragraph(spans)
                if spans.iter().any(|s| s.bold && s.text == "important")
        ));

        let partial_code = parse_streaming_markdown("Run `cargo test");
        assert!(matches!(
            &partial_code[0],
            MarkdownBlock::Paragraph(spans)
                if spans.iter().any(|s| s.code && s.text == "cargo test")
        ));

        let partial_fence = stabilize_streaming_markdown("```rust\nlet x = [a](b");
        assert_eq!(partial_fence, "```rust\nlet x = [a](b");
    }
}
