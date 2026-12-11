use super::*;

fn doc(text: &str) -> Document {
    Document::parse(text)
}

fn plain(d: &Document, text: &Text) -> String {
    text.plain(d.source())
}

/// The display text of `text` with each styled stretch wrapped: `*…*` emphasis, `**…**`
/// strong, `` `…` `` code, `[…]` link, `~…~` struck.
fn shown(d: &Document, text: &Text) -> String {
    let (display, runs) = text.styled(d.source());
    let mut out = String::new();
    let mut at = 0;
    for run in runs {
        let piece = &display[at..at + run.len];
        at += run.len;
        let mut wrapped = piece.to_owned();
        for (mark, open, close) in [
            (Marks::CODE, "`", "`"),
            (Marks::EMPHASIS, "*", "*"),
            (Marks::STRONG, "**", "**"),
            (Marks::STRIKE, "~", "~"),
            (Marks::LINK, "[", "]"),
        ] {
            if run.marks.contains(mark) {
                wrapped = format!("{open}{wrapped}{close}");
            }
        }
        out.push_str(&wrapped);
    }
    out
}

fn only_paragraph(text: &str) -> String {
    let d = doc(text);
    match d.blocks() {
        [Block::Paragraph(p)] => shown(&d, p),
        other => panic!("expected one paragraph, got {other:?}"),
    }
}

#[test]
fn emphasis_strong_code_and_links() {
    assert_eq!(only_paragraph("Keep **Balanced** as the default"), "Keep **Balanced** as the default");
    assert_eq!(only_paragraph("an *emphasised* word"), "an *emphasised* word");
    assert_eq!(only_paragraph("snake_case_name stays"), "snake_case_name stays");
    assert_eq!(only_paragraph("2 * 3 * 4"), "2 * 3 * 4");
    assert_eq!(only_paragraph("***both***"), "***both***");
    assert_eq!(only_paragraph("saved in `settings.json` now"), "saved in `settings.json` now");
    assert_eq!(only_paragraph("``a ` b``"), "`a ` b`");
    assert_eq!(only_paragraph("see [the docs](https://x.dev/a_(b)) here"), "see [the docs] here");
    assert_eq!(only_paragraph("~~gone~~ but ~one~"), "~gone~ but ~one~");
    assert_eq!(only_paragraph(r"not \*emphasis\*"), "not *emphasis*");
    assert_eq!(only_paragraph("<https://example.com>"), "[https://example.com]");
    assert_eq!(only_paragraph("**unclosed bold"), "**unclosed bold");
    assert_eq!(only_paragraph("[not a link] and [x]"), "[not a link] and [x]");
}

#[test]
fn links_keep_their_destination() {
    let d = doc("[jev](https://jev.dev \"title\")");
    let Block::Paragraph(p) = &d.blocks()[0] else { panic!() };
    let href = p.inlines[0].href.clone().map(|r| &d.source()[r]);
    assert_eq!(href, Some("https://jev.dev"));
}

#[test]
fn soft_and_hard_breaks() {
    let d = doc("one\n  two  \nthree\\\nfour");
    let Block::Paragraph(p) = &d.blocks()[0] else { panic!() };
    assert_eq!(plain(&d, p), "one two\nthree\nfour");
}

#[test]
fn headings_rules_and_paragraphs() {
    let d = doc("# Title #\n\nSome text\nwraps here.\n### Results on 412 turns\n---\n#nope");
    let kinds: Vec<String> = d
        .blocks()
        .iter()
        .map(|b| match b {
            Block::Heading { level, text } => format!("h{level}:{}", plain(&d, text)),
            Block::Paragraph(p) => format!("p:{}", plain(&d, p)),
            Block::Rule => "hr".into(),
            other => format!("{other:?}"),
        })
        .collect();
    assert_eq!(kinds, ["h1:Title", "p:Some text wraps here.", "h3:Results on 412 turns", "hr", "p:#nope"]);
}

#[test]
fn fenced_code_with_language() {
    let src = "Before:\n  ```toml title\n  [router.weights]\n  default = \"balanced\"\n  ```\nafter";
    let d = doc(src);
    let Block::Code(code) = &d.blocks()[1] else { panic!("{:?}", d.blocks()) };
    assert_eq!(code.lang(d.source()), Some("toml"));
    assert!(code.closed);
    assert_eq!(code.text(d.source()), "[router.weights]\ndefault = \"balanced\"");
    assert!(matches!(&d.blocks()[2], Block::Paragraph(_)));
}

#[test]
fn an_unclosed_fence_runs_to_the_end() {
    let d = doc("```\nfn main() {}\n\n# not a heading");
    let [Block::Code(code)] = d.blocks() else { panic!("{:?}", d.blocks()) };
    assert!(!code.closed);
    assert_eq!(code.lang, None);
    assert_eq!(code.lines(d.source()).collect::<Vec<_>>(), ["fn main() {}", "", "# not a heading"]);
}

#[test]
fn lists_tasks_and_nesting() {
    let src = "1. Keep **Balanced**;\n   it loses 5 points.\n2. Switch refactors:\n   - nested\n     - deeper\n\n- [x] Weights file read\n- [ ] Apply the change";
    let d = doc(src);
    let [Block::List(items)] = d.blocks() else { panic!("{:?}", d.blocks()) };
    let summary: Vec<(u8, ListMarker, Option<bool>, String)> =
        items.iter().map(|i| (i.depth, i.marker, i.task, plain(&d, &i.text))).collect();
    assert_eq!(
        summary,
        [
            (0, ListMarker::Number(1), None, "Keep Balanced; it loses 5 points.".to_owned()),
            (0, ListMarker::Number(2), None, "Switch refactors:".to_owned()),
            (1, ListMarker::Bullet, None, "nested".to_owned()),
            (2, ListMarker::Bullet, None, "deeper".to_owned()),
            (0, ListMarker::Bullet, Some(true), "Weights file read".to_owned()),
            (0, ListMarker::Bullet, Some(false), "Apply the change".to_owned()),
        ]
    );
}

#[test]
fn a_list_ends_at_a_paragraph_after_a_blank_line() {
    let d = doc("- one\n- two\n\nAfter the list.");
    assert!(matches!(d.blocks(), [Block::List(items), Block::Paragraph(_)] if items.len() == 2));
    let d = doc("Intro:\n- one");
    assert!(matches!(d.blocks(), [Block::Paragraph(_), Block::List(_)]));
}

#[test]
fn block_quotes_with_lazy_lines() {
    let d = doc("> First **line**\nlazy continuation\n>\n> Second\n\nout");
    let [Block::Quote(paragraphs), Block::Paragraph(_)] = d.blocks() else { panic!("{:?}", d.blocks()) };
    let texts: Vec<String> = paragraphs.iter().map(|p| shown(&d, p)).collect();
    assert_eq!(texts, ["First **line** lazy continuation", "Second"]);
}

#[test]
fn tables_with_alignment_and_inline_styles() {
    let src = "Results:\n| Weighting | Accepted | Retries |\n| :-- | :-: | --: |\n| **Balanced** (now) | 86% | 41 |\n| `cost` \\| first | 79% |\n\nAfter.";
    let d = doc(src);
    let [Block::Paragraph(_), Block::Table(table), Block::Paragraph(_)] = d.blocks() else { panic!("{:?}", d.blocks()) };
    assert_eq!(table.align, [Align::Left, Align::Center, Align::Right]);
    let head: Vec<String> = table.head.iter().map(|c| plain(&d, c)).collect();
    assert_eq!(head, ["Weighting", "Accepted", "Retries"]);
    let rows: Vec<Vec<String>> = table.rows.iter().map(|r| r.iter().map(|c| shown(&d, c)).collect()).collect();
    assert_eq!(rows, [vec!["**Balanced** (now)", "86%", "41"], vec!["`cost` | first", "79%", ""]]);
}

#[test]
fn a_pipe_line_without_a_delimiter_row_is_a_paragraph() {
    let d = doc("a | b\nc | d");
    assert!(matches!(d.blocks(), [Block::Paragraph(_)]));
}

#[test]
fn right_to_left_per_paragraph() {
    let src = "أضفت عنصر **المظهر** بثلاثة خيارات، يُحفظ في `settings.json`.\n\n`settings.json` Thanks — חלון המגש\n\n1. شغّلت اختبارات الإعدادات";
    let d = doc(src);
    let directions: Vec<Direction> = d
        .blocks()
        .iter()
        .map(|b| match b {
            Block::Paragraph(p) => p.direction,
            Block::List(items) => items[0].text.direction,
            _ => panic!(),
        })
        .collect();
    assert_eq!(directions, [Direction::Rtl, Direction::Ltr, Direction::Rtl]);
}

#[test]
fn streaming_closes_what_the_tail_left_open() {
    let mut d = Document::new();
    d.push_str("Keep **Bal");
    let Block::Paragraph(p) = &d.blocks()[0] else { panic!() };
    assert_eq!(shown(&d, p), "Keep **Bal**");
    d.push_str("anced** and `cod");
    let Block::Paragraph(p) = &d.blocks()[0] else { panic!() };
    assert_eq!(shown(&d, p), "Keep **Balanced** and `cod`");
    d.push_str(" [docs](https://x");
    let Block::Paragraph(p) = &d.blocks()[0] else { panic!() };
    assert_eq!(shown(&d, p), "Keep **Balanced** and `cod [docs](https://x`");
    d.finish();
    let Block::Paragraph(p) = &d.blocks()[0] else { panic!() };
    assert_eq!(shown(&d, p), "Keep **Balanced** and `cod [docs](https://x");
}

#[test]
fn push_reports_the_first_changed_block() {
    let mut d = Document::new();
    assert_eq!(d.push_str("# Title\n\nFirst paragraph.\n\nSec"), 0);
    assert_eq!(d.blocks().len(), 3);
    assert_eq!(d.push_str("ond"), 2, "only the streaming tail changes");
    assert_eq!(d.push_str(" paragraph.\n\n- item"), 2);
    assert_eq!(d.blocks().len(), 4);
}

#[test]
fn set_parses_from_the_start_when_the_text_is_not_an_extension() {
    let mut d = Document::new();
    d.set("Hello **world**");
    assert_eq!(d.set("Goodbye"), 0);
    d.finish();
    assert_eq!(d.blocks(), doc("Goodbye").blocks());
}

// ---------- property-style tests ----------

/// A small deterministic generator (xorshift64*), so the tests need no crate and replay.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// Markdown-ish text from pieces that hit every construct and its broken forms.
fn random_markdown(rng: &mut Rng, pieces: usize) -> String {
    const PIECES: &[&str] = &[
        "word ", "other ", "**", "*", "_", "__", "~~", "`", "``", "[", "]", "(", ")", "](https://a.b/c)", "\\", "\n", "\n\n",
        "# ", "### ", "- ", "1. ", "- [ ] ", "- [x] ", "  ", "> ", "```", "```rust\n", "~~~", "| ", " | ", "|---|---|\n",
        "| :-- | --: |\n", "---\n", "<https://x.y>", "أضف ", "חלון ", "日本 ", "é", "\t", "\r\n", "12. ", "+ ", "***", "|",
    ];
    let mut out = String::new();
    for _ in 0..pieces {
        out.push_str(PIECES[rng.below(PIECES.len())]);
    }
    out
}

/// Every range a document hands out is inside its source and on character boundaries.
fn assert_well_formed(d: &Document) {
    let src = d.source();
    let ok = |r: &std::ops::Range<usize>| r.start <= r.end && r.end <= src.len() && src.is_char_boundary(r.start) && src.is_char_boundary(r.end);
    let check_text = |t: &Text| {
        assert!(ok(&t.range), "text range {:?} in {src:?}", t.range);
        let mut last = t.range.start;
        for inline in &t.inlines {
            assert!(ok(&inline.range), "inline {inline:?} in {src:?}");
            assert!(inline.range.start >= last, "inlines out of order in {src:?}: {:?}", t.inlines);
            assert!(inline.range.end <= t.range.end, "inline past its text in {src:?}");
            last = inline.range.end;
            if let Some(href) = &inline.href {
                assert!(ok(href));
            }
        }
        let (display, runs) = t.styled(src);
        assert_eq!(runs.iter().map(|r| r.len).sum::<usize>(), display.len());
    };
    for block in d.blocks() {
        match block {
            Block::Paragraph(t) | Block::Heading { text: t, .. } => check_text(t),
            Block::List(items) => items.iter().for_each(|i| check_text(&i.text)),
            Block::Quote(ps) => ps.iter().for_each(check_text),
            Block::Code(code) => {
                assert!(ok(&code.body));
                if let Some(lang) = &code.lang {
                    assert!(ok(lang));
                }
                let _ = code.text(src);
            }
            Block::Table(table) => {
                assert_eq!(table.head.len(), table.columns());
                table.head.iter().for_each(check_text);
                for row in &table.rows {
                    assert_eq!(row.len(), table.columns());
                    row.iter().for_each(check_text);
                }
            }
            Block::Rule => {}
        }
    }
}

/// The text cut into chunks of random sizes, on character boundaries.
fn chunks<'a>(rng: &mut Rng, text: &'a str) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let mut end = (at + 1 + rng.below(12)).min(text.len());
        while !text.is_char_boundary(end) {
            end += 1;
        }
        out.push(&text[at..end]);
        at = end;
    }
    out
}

#[test]
fn streaming_in_chunks_matches_parsing_at_once() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for case in 0..1500 {
        let pieces = 1 + rng.below(60);
        let text = random_markdown(&mut rng, pieces);
        let mut streamed = Document::new();
        for chunk in chunks(&mut rng, &text) {
            let before: Vec<Block> = streamed.blocks().to_vec();
            let changed = streamed.push_str(chunk);
            assert!(changed <= streamed.blocks().len());
            assert_eq!(&before[..changed.min(before.len())], &streamed.blocks()[..changed.min(before.len())]);
            let mut at_once = Document::new();
            at_once.push_str(streamed.source());
            assert_eq!(streamed.blocks(), at_once.blocks(), "case {case}: streaming {:?}", streamed.source());
            assert_well_formed(&streamed);
        }
        streamed.finish();
        assert_eq!(streamed.blocks(), doc(&text).blocks(), "case {case}: finished {text:?}");
        assert_well_formed(&streamed);
    }
}

#[test]
fn every_prefix_of_a_reply_parses() {
    let text = SAMPLE;
    let mut at = 0;
    while at <= text.len() {
        if text.is_char_boundary(at) {
            let mut d = Document::new();
            d.push_str(&text[..at]);
            assert_well_formed(&d);
            d.finish();
            assert_well_formed(&d);
        }
        at += 1;
    }
}

#[test]
fn styled_text_never_shows_matched_markers() {
    let mut rng = Rng(7);
    const WORDS: &[&str] = &["alpha", "beta", "gamma", "δέλτα", "شغّلت"];
    for _ in 0..500 {
        let word = WORDS[rng.below(WORDS.len())];
        let (open, close) = [("**", "**"), ("*", "*"), ("_", "_"), ("`", "`"), ("~~", "~~"), ("[", "](u)")][rng.below(6)];
        let text = format!("x {open}{word}{close} y");
        let d = doc(&text);
        let Block::Paragraph(p) = &d.blocks()[0] else { panic!() };
        assert_eq!(p.plain(d.source()), format!("x {word} y"), "{text}");
    }
}

/// A reply with every construct, as an agent writes one.
pub(super) const SAMPLE: &str = "### Results on 412 turns\n\n| Weighting | Accepted | Retries | Plan used |\n| :-- | --: | --: | --: |\n| Balanced (now) | 86% | 41 | 62% |\n| Cost-first | 79% | 77 | 38% |\n| Quality-first | 91% | 22 | 88% |\n\n### What I'd use\n\n1. Keep **Balanced** as the default; it loses 5 points of acceptance against Quality-first but uses a third less plan.\n2. Switch refactors to Quality-first, where retries cost the most:\n\n```toml\n[router.weights]\ndefault  = \"balanced\"\nrefactor = { profile = \"quality-first\", min_context = 200_000, fallback = [\"codex\", \"claude\"] }\n```\n\n- [x] Weights file read\n- [ ] Apply the change (needs Edit mode)\n\n> A *quoted* note with `code` and a [link](https://jev.dev).\n\nأضفت عنصر **المظهر** بثلاثة خيارات.\n";

#[test]
#[ignore = "measures throughput; run with --release -- --ignored --nocapture"]
fn throughput() {
    let mut text = String::new();
    while text.len() < 16 << 20 {
        text.push_str(SAMPLE);
        text.push('\n');
    }
    let started = std::time::Instant::now();
    let rounds = 5;
    let mut blocks = 0;
    for _ in 0..rounds {
        blocks += Document::parse(&text).blocks().len();
    }
    let secs = started.elapsed().as_secs_f64();
    let mb = (text.len() * rounds) as f64 / 1e6;
    println!("full parse: {:.0} MB/s ({blocks} blocks)", mb / secs);

    // Streaming: a 64 KB reply arriving 24 bytes at a time.
    let reply = &text[..64 << 10];
    let reply = &reply[..reply.char_indices().last().map_or(0, |(i, _)| i)];
    let started = std::time::Instant::now();
    let mut d = Document::new();
    let mut at = 0;
    let mut pushes = 0;
    while at < reply.len() {
        let mut end = (at + 24).min(reply.len());
        while !reply.is_char_boundary(end) {
            end += 1;
        }
        d.push_str(&reply[at..end]);
        at = end;
        pushes += 1;
    }
    let secs = started.elapsed().as_secs_f64();
    println!(
        "streaming: {pushes} pushes of 24 B in {:.1} ms, {:.1} µs per push, {:.0} MB/s of reply",
        secs * 1e3,
        secs * 1e6 / f64::from(pushes),
        reply.len() as f64 / 1e6 / secs
    );
}
