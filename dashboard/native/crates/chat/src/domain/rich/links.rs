//! Which words of a reply open a web page: a link whose destination is a web address, and a
//! bare web address in the text (`https://…`, `www.…`, `github.com/…`). A link to a path or an
//! anchor stays plain, as in the Svelte app. What is opened is checked once more where it is
//! opened (`jev_usage_io::weblink::web_address`).

use std::ops::Range;

use super::{Marks, Run};

/// What a bare address starts with, as a person writes it.
const STARTS: [&str; 4] = ["https://", "http://", "www.", "github.com/"];

/// What an address never ends with (sentence punctuation after it).
const TRAILING: &[char] = &['.', ',', ';', ':', '!', '?', '\'', '"'];

/// A piece of a paragraph's display text that opens a web page.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Link {
    /// Where it is in the display text.
    pub range: Range<usize>,
    /// The address to open: it starts with `http://` or `https://`.
    pub href: String,
}

/// The web address `text` stands for, ready for the browser (`www.` and `github.com/` gain
/// `https://`), or `None` when it is not one (a path, `mailto:`, an anchor).
pub fn web_href(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || text.chars().any(char::is_whitespace) {
        return None;
    }
    let after = |start: &str| text.get(..start.len()).filter(|head| head.eq_ignore_ascii_case(start)).and_then(|_| text.get(start.len()..)).filter(|rest| !rest.is_empty());
    if after("http://").or_else(|| after("https://")).is_some() {
        return Some(text.to_owned());
    }
    if after("www.").or_else(|| after("github.com/")).is_some() {
        return Some(format!("https://{text}"));
    }
    None
}

/// Where the bare web addresses in `text` are: each starts at a word's edge and runs to the
/// next space, `<`, `>`, `(` or `)`, without the punctuation that ends a sentence.
pub fn address_ranges(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let Some(start) = (at..text.len()).find(|&i| text.is_char_boundary(i) && starts_address(text, i)) else { break };
        let run = text[start..].find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '(' | ')')).map_or(text.len(), |n| start + n);
        let end = start + text[start..run].trim_end_matches(TRAILING).len();
        let prefix = STARTS.iter().find(|s| text.get(start..start + s.len()).is_some_and(|head| head.eq_ignore_ascii_case(s))).map_or(0, |s| s.len());
        if end > start + prefix {
            found.push(start..end);
        }
        at = run.max(start + 1);
    }
    found
}

/// Whether an address starts at byte `i`: one of [`STARTS`], after a non-word character.
fn starts_address(text: &str, i: usize) -> bool {
    let word_before = text[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_');
    !word_before && STARTS.iter().any(|s| text.get(i..i + s.len()).is_some_and(|head| head.eq_ignore_ascii_case(s)))
}

/// A paragraph's `runs` (of `display`, read from `source`) with its bare web addresses set as
/// links too, and where each web link is. A link to a path or an anchor is drawn as a link
/// but opens nothing; code is never a link.
pub fn linked(display: &str, runs: Vec<Run>, source: &str) -> (Vec<Run>, Vec<Link>) {
    let mut out = Vec::with_capacity(runs.len());
    let mut links = Vec::new();
    let mut at = 0;
    for run in runs {
        let range = at..at + run.len;
        at = range.end;
        if run.marks.contains(Marks::LINK) {
            let href = run.href.clone().and_then(|r| source.get(r)).and_then(web_href);
            links.extend(href.map(|href| Link { range, href }));
            out.push(run);
            continue;
        }
        let shown = if run.marks.contains(Marks::CODE) { None } else { display.get(range.clone()) };
        let mut from = 0;
        for found in shown.map(address_ranges).unwrap_or_default() {
            let Some(href) = web_href(&display[range.start + found.start..range.start + found.end]) else { continue };
            if found.start > from {
                out.push(Run { len: found.start - from, ..run.clone() });
            }
            out.push(Run { len: found.len(), marks: run.marks.with(Marks::LINK), href: None });
            links.push(Link { range: range.start + found.start..range.start + found.end, href });
            from = found.end;
        }
        if from < run.len {
            out.push(Run { len: run.len - from, ..run });
        }
    }
    (out, links)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::rich::{Block, Document};

    #[test]
    fn only_web_addresses_are_web_hrefs() {
        assert_eq!(web_href("https://jev.dev/a").as_deref(), Some("https://jev.dev/a"));
        assert_eq!(web_href(" HTTP://X.dev ").as_deref(), Some("HTTP://X.dev"));
        assert_eq!(web_href("www.jev.dev").as_deref(), Some("https://www.jev.dev"));
        assert_eq!(web_href("github.com/jev/router").as_deref(), Some("https://github.com/jev/router"));
        for no in ["", "https://", "www.", "src/main.rs", "mailto:a@b.c", "#anchor", "file:///etc/passwd", "https://a b", "javascript:alert(1)"] {
            assert_eq!(web_href(no), None, "{no:?}");
        }
    }

    #[test]
    fn a_bare_address_stops_before_the_sentence_punctuation() {
        let text = "See https://jev.dev/a?b=1, or (www.jev.dev). Not xhttps://no.dev, nor github.com/ alone.";
        let found: Vec<&str> = address_ranges(text).into_iter().map(|r| &text[r]).collect();
        assert_eq!(found, ["https://jev.dev/a?b=1", "www.jev.dev"]);
        assert!(address_ranges("héllo wörld ünï").is_empty());
        assert_eq!(address_ranges("https://a.dev\nhttps://b.dev").len(), 2);
    }

    /// The links as (text, address) and the pieces as (text, is a link).
    type Found = (Vec<(String, String)>, Vec<(String, bool)>);

    fn links_of(markdown: &str) -> Found {
        let doc = Document::parse(markdown);
        let Block::Paragraph(p) = &doc.blocks()[0] else { panic!("a paragraph") };
        let (display, runs) = p.styled(doc.source());
        let (runs, links) = linked(&display, runs, doc.source());
        let mut at = 0;
        let pieces = runs.iter().map(|run| {
            at += run.len;
            (display[at - run.len..at].to_owned(), run.marks.contains(Marks::LINK))
        });
        let links = links.into_iter().map(|l| (display[l.range].to_owned(), l.href)).collect();
        (links, pieces.collect())
    }

    #[test]
    fn links_and_bare_addresses_open_but_code_and_paths_do_not() {
        let (links, pieces) = links_of("the [docs](https://x.dev/a) and www.jev.dev.");
        assert_eq!(links, [("docs".into(), "https://x.dev/a".into()), ("www.jev.dev".into(), "https://www.jev.dev".into())]);
        assert_eq!(pieces, [("the ".into(), false), ("docs".into(), true), (" and ".into(), false), ("www.jev.dev".into(), true), (".".into(), false)]);
        let (links, pieces) = links_of("a [file](src/lib.rs) and `https://in.code` too");
        assert!(links.is_empty());
        assert!(pieces.iter().any(|(text, link)| text == "file" && *link), "a path is drawn as a link");
        assert!(pieces.iter().all(|(text, link)| !(text.contains("in.code") && *link)));
        assert_eq!(links_of("<https://example.com>").0.len(), 1);
    }
}
