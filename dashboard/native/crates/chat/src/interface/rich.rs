//! Rich replies drawn: paragraphs, headings, lists and tasks, block quotes, code blocks with
//! their Copy button, tables ([`super::table`]) and right-to-left paragraphs.
//!
//! [`RichModel`] holds what is drawn, built from a [`Document`]'s blocks once per change (the
//! display text of each paragraph and its runs, shared); [`blocks`] draws it each frame.
//! While a reply streams, [`RichModel::sync`] rebuilds only the blocks from the first one
//! that changed. Numbers follow `ChatStates.tsx`: body 16/26 (15/24 compact) in DM Sans,
//! headings 17/24 bold (16 compact), inline code DM Mono at 90% on the chip, numbered items
//! with an 18 px bold number, items a block gap apart, tasks ☑ (added) and ☐ (faint) 2 apart, and the code block: a
//! chip header (the language in DM Mono 12, Copy), lines in DM Mono 13/20 (12 compact) that
//! scroll sideways under a 24 px fade.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use gpui::{
    div, font, linear_color_stop, linear_gradient, point, prelude::*, relative, size, AnyElement, App,
    AvailableSpace, Bounds, ClipboardItem, Div, Element, ElementId, FontFeatures, FontStyle, FontWeight, GlobalElementId,
    Hsla, InspectorElementId, InteractiveText, LayoutId, Pixels, ShapedLine, SharedString, StrikethroughStyle, Style, StyledText,
    TextAlign, TextRun, UnderlineStyle, Window,
};
use waffle::zoom::Borders;
use waffle::px;
use waffle::button::{button, Look};
use waffle::select::{Scope, SelKey, Selectable};
use waffle::{face, root_font, Waffle};

use super::table::{self, TableModel};
use crate::domain::layout::ChatLayout;
use crate::domain::rich::{linked, Block, Code, Direction, Document, Link, ListMarker, Marks, Run, Text};

/// A task box's width (☑, ☐), as the design's fallback face sets it.
const TASK_BOX: f32 = 14.5;

/// The Copy button's label.
pub const COPY: &str = "Copy";

/// The sizes a reply's blocks are drawn at, from the chat's layout.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RichSizes {
    /// Compact: tables stack to cards, code is 12 px.
    pub compact: bool,
    /// Body text size.
    pub body: f32,
    /// Body line height.
    pub line: f32,
    /// The space between blocks: 14 beside the speaker's gutter, 10 stacked.
    pub gap: f32,
}

impl RichSizes {
    /// The sizes for `layout`.
    pub fn of(layout: &ChatLayout) -> Self {
        Self { compact: layout.compact(), body: layout.body, line: layout.line, gap: if layout.gutter() { 14.0 } else { 10.0 } }
    }

    /// A heading's size: 17 (16 compact) from level 3 down, larger above.
    pub fn heading(&self, level: u8) -> f32 {
        let base = if self.compact { 16.0 } else { 17.0 };
        match level {
            1 => base + 4.0,
            2 => base + 2.0,
            _ => base,
        }
    }

    /// The code block's text size.
    pub fn code(&self) -> f32 {
        if self.compact {
            12.0
        } else {
            13.0
        }
    }
}

/// A paragraph ready to draw: its display text, its runs of one style and its direction.
#[derive(Clone, Debug)]
pub struct Paragraph {
    text: SharedString,
    runs: Rc<[Run]>,
    rtl: bool,
    /// Where it opens a web page.
    links: Rc<[Link]>,
    /// Names it among the clickable text on screen.
    id: u64,
}

/// Counts the paragraphs that have links, to name each one.
static NEXT_LINKED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Opens `address` in the person's browser when it is a web address; anything else is left
/// alone.
fn open_link(address: &str, cx: &mut App) {
    if let Ok(address) = jev_usage_io::weblink::web_address(address) {
        cx.open_url(address);
    }
}

impl Paragraph {
    /// `text` of `source`, styled.
    pub fn new(text: &Text, source: &str) -> Self {
        let (display, runs) = text.styled(source);
        let (runs, links) = linked(&display, runs, source);
        let id = if links.is_empty() { 0 } else { NEXT_LINKED.fetch_add(1, std::sync::atomic::Ordering::Relaxed) };
        Self { text: display.into(), runs: runs.into(), rtl: text.direction == Direction::Rtl, links: links.into(), id }
    }

    /// Its display text.
    pub fn text(&self) -> &SharedString {
        &self.text
    }

    /// Whether all of it is bold: a label for the list that follows ("Bugs").
    pub fn is_label(&self) -> bool {
        !self.runs.is_empty() && self.runs.iter().all(|run| run.marks.contains(Marks::STRONG))
    }

    /// Whether it runs right to left.
    pub fn rtl(&self) -> bool {
        self.rtl
    }

    /// Its runs in `color`, `weight` unless a run is strong, numbers tabular when `tabular`.
    pub fn runs(&self, color: Hsla, weight: FontWeight, tabular: bool, t: &Waffle) -> Vec<TextRun> {
        self.runs.iter().map(|run| text_run(run, color, weight, tabular, t)).collect()
    }

    /// The text drawn with [`Paragraph::runs`].
    pub fn styled(&self, color: Hsla, weight: FontWeight, tabular: bool, t: &Waffle) -> StyledText {
        StyledText::new(self.text.clone()).with_runs(self.runs(color, weight, tabular, t))
    }

    /// The text drawn at `size` on `line` px lines: as [`Paragraph::styled`] when it runs
    /// left to right, else wrapped and right-aligned by [`RtlText`], since GPUI's own wrapping
    /// measures right-to-left runs backwards.
    ///
    /// With a `key`, left-to-right text can be selected with the mouse and copied.
    pub fn element(&self, key: Option<SelKey>, color: Hsla, weight: FontWeight, size: f32, line: f32, t: &Waffle) -> AnyElement {
        if self.rtl {
            RtlText { text: self.text.clone(), runs: self.runs(color, weight, false, t), size: px(size), line: px(line) }.into_any_element()
        } else if let Some(key) = key {
            let text = Selectable::new(key, self.text.clone(), self.styled(color, weight, false, t), highlight(t));
            if self.links.is_empty() {
                text.into_any_element()
            } else {
                let ranges = self.links.iter().map(|link| link.range.clone()).collect();
                let links = Rc::clone(&self.links);
                text.links(ranges, Rc::new(move |at, _, cx| {
                    if let Some(link) = links.get(at) {
                        open_link(&link.href, cx);
                    }
                }))
                .into_any_element()
            }
        } else if self.links.is_empty() {
            self.styled(color, weight, false, t).into_any_element()
        } else {
            let ranges = self.links.iter().map(|link| link.range.clone()).collect();
            let links = Rc::clone(&self.links);
            InteractiveText::new(ElementId::Integer(self.id), self.styled(color, weight, false, t))
                .on_click(ranges, move |at, _, cx| {
                    if let Some(link) = links.get(at) {
                        open_link(&link.href, cx);
                    }
                })
                .into_any_element()
        }
    }
}

/// The mark behind selected text.
pub fn highlight(t: &Waffle) -> Hsla {
    t.ink.opacity(0.16)
}

/// The font of body text at `weight`: DM Sans, the marks face and the system's faces after
/// it (Arabic and Hebrew come from the system).
fn sans(weight: FontWeight, tabular: bool) -> gpui::Font {
    let mut base = root_font();
    base.weight = weight;
    if tabular {
        base.features = tabular_numbers();
    }
    base
}

fn tabular_numbers() -> FontFeatures {
    FontFeatures(std::sync::Arc::new(vec![("tnum".to_owned(), 1)]))
}

/// One run drawn: strong bold, emphasis italic, code in DM Mono at 90% on the chip, links
/// underlined, struck text struck through.
fn text_run(run: &Run, color: Hsla, weight: FontWeight, tabular: bool, t: &Waffle) -> TextRun {
    let marks = run.marks;
    let mut font = if marks.contains(Marks::CODE) {
        font(face::MONO_90)
    } else {
        sans(if marks.contains(Marks::STRONG) { FontWeight::BOLD } else { weight }, tabular)
    };
    if marks.contains(Marks::EMPHASIS) {
        font.style = FontStyle::Italic;
    }
    let line = |on: bool| on.then_some(px(1.0));
    TextRun {
        len: run.len,
        font,
        color,
        background_color: marks.contains(Marks::CODE).then_some(t.chip),
        underline: line(marks.contains(Marks::LINK)).map(|thickness| UnderlineStyle { thickness, color: Some(color), wavy: false }),
        strikethrough: line(marks.contains(Marks::STRIKE)).map(|thickness| StrikethroughStyle { thickness, color: Some(color) }),
    }
}

/// A list item ready to draw.
#[derive(Clone, Debug)]
pub struct ItemModel {
    depth: u8,
    /// "1.", "•", or none for a task.
    marker: SharedString,
    task: Option<bool>,
    text: Paragraph,
}

/// A code block ready to draw.
#[derive(Clone, Debug)]
pub struct CodeModel {
    lang: SharedString,
    lines: Rc<[SharedString]>,
    /// What Copy puts on the clipboard.
    copy: SharedString,
}

impl CodeModel {
    fn new(code: &Code, source: &str) -> Self {
        Self {
            lang: SharedString::from(code.lang(source).unwrap_or("").to_owned()),
            lines: code.lines(source).map(|line| SharedString::from(line.to_owned())).collect(),
            copy: code.text(source).into(),
        }
    }
}

/// One block ready to draw.
#[derive(Clone, Debug)]
pub enum BlockModel {
    /// A paragraph.
    Paragraph(Paragraph),
    /// A heading and its level.
    Heading(u8, Paragraph),
    /// A list's items.
    List(Rc<[ItemModel]>),
    /// A block quote's paragraphs.
    Quote(Rc<[Paragraph]>),
    /// A code block.
    Code(CodeModel),
    /// A table.
    Table(Rc<TableModel>),
    /// A rule.
    Rule,
}

impl BlockModel {
    /// `block` of `source`, ready to draw.
    pub fn new(block: &Block, source: &str) -> Self {
        let paragraph = |text: &Text| Paragraph::new(text, source);
        match block {
            Block::Paragraph(text) => Self::Paragraph(paragraph(text)),
            Block::Heading { level, text } => Self::Heading(*level, paragraph(text)),
            Block::List(items) => Self::List(
                items
                    .iter()
                    .map(|item| ItemModel {
                        depth: item.depth,
                        marker: match (item.task, item.marker) {
                            (Some(_), _) => SharedString::default(),
                            (None, ListMarker::Bullet) => SharedString::new_static("•"),
                            (None, ListMarker::Number(n)) => SharedString::from(format!("{n}.")),
                        },
                        task: item.task,
                        text: paragraph(&item.text),
                    })
                    .collect(),
            ),
            Block::Quote(paragraphs) => Self::Quote(paragraphs.iter().map(paragraph).collect()),
            Block::Code(code) => Self::Code(CodeModel::new(code, source)),
            Block::Table(t) => Self::Table(Rc::new(TableModel::new(t, source))),
            Block::Rule => Self::Rule,
        }
    }
}

/// A reply's blocks, ready to draw.
#[derive(Clone, Debug, Default)]
pub struct RichModel {
    blocks: Vec<BlockModel>,
}

impl RichModel {
    /// The blocks of `doc`.
    pub fn new(doc: &Document) -> Self {
        let mut model = Self::default();
        model.sync(doc, 0);
        model
    }

    /// Brings the model up to `doc`, rebuilding the blocks from `from` (what
    /// [`Document::push_str`] returned) on.
    pub fn sync(&mut self, doc: &Document, from: usize) {
        let from = from.min(self.blocks.len());
        self.blocks.truncate(from);
        self.blocks.extend(doc.blocks()[from.min(doc.blocks().len())..].iter().map(|b| BlockModel::new(b, doc.source())));
    }

    /// The blocks.
    pub fn blocks(&self) -> &[BlockModel] {
        &self.blocks
    }
}

/// A paragraph's box: body size and line height, aligned to its direction's start.
fn prose(sizes: RichSizes, rtl: bool) -> Div {
    div().text_size(px(sizes.body)).line_height(px(sizes.line)).when(rtl, |d| d.text_right())
}

fn paragraph(p: &Paragraph, key: Option<SelKey>, sizes: RichSizes, t: &Waffle) -> Div {
    prose(sizes, p.rtl).child(p.element(key, t.ink, FontWeight::NORMAL, sizes.body, sizes.line, t))
}

fn heading(level: u8, p: &Paragraph, key: Option<SelKey>, sizes: RichSizes, t: &Waffle) -> Div {
    div()
        .mt(px(4.0))
        .text_size(px(sizes.heading(level)))
        .line_height(px(24.0))
        .when(p.rtl, |d| d.text_right())
        .child(p.element(key, t.ink, FontWeight::BOLD, sizes.heading(level), 24.0, t))
}

/// The space between a bold label and its list, and between that list's items (the long
/// turn's "Bugs" and "Consistency" groups).
const LABELLED_GAP: f32 = 4.0;

/// A list: numbered and bulleted items `gap` apart (tasks 2), each nested level 22 in; the marker
/// in an 18 px column, a task's box in added (done) or faint.
fn list(items: &[ItemModel], keys: Option<(Scope, usize)>, gap: f32, sizes: RichSizes, t: &Waffle) -> Div {
    let tasks = items.iter().all(|item| item.task.is_some());
    div().flex().flex_col().gap(px(if tasks { 2.0 } else { gap })).children(items.iter().enumerate().map(|(n, item)| {
        let mark = match item.task {
            Some(done) => div().flex_none().w(px(TASK_BOX)).text_color(if done { t.added } else { t.faint }).child(if done { "☑" } else { "☐" }),
            None => div().flex_none().w(px(18.0)).font_weight(FontWeight::BOLD).child(item.marker.clone()),
        };
        prose(sizes, false)
            .flex()
            .gap(px(8.0))
            .when(item.text.rtl, |row| row.flex_row_reverse())
            .when(item.depth > 0, |row| {
                let inset = px(f32::from(item.depth) * 22.0);
                if item.text.rtl {
                    row.pr(inset)
                } else {
                    row.pl(inset)
                }
            })
            .child(mark)
            .child(paragraph(&item.text, keys.map(|(scope, block)| scope.key(block, n)), sizes, t).flex_1().min_w_0())
    }))
}

/// A block quote: a 2 px rule at its start, 12 in, its paragraphs muted.
fn quote(paragraphs: &[Paragraph], keys: Option<(Scope, usize)>, sizes: RichSizes, t: &Waffle) -> Div {
    let rtl = paragraphs.first().is_some_and(Paragraph::rtl);
    div()
        .flex()
        .flex_col()
        .gap(px(sizes.gap))
        .border_color(t.rule)
        .map(|d| if rtl { d.border_r_w(2.0).pr(px(12.0)) } else { d.border_l_w(2.0).pl(px(12.0)) })
        .children(paragraphs.iter().enumerate().map(|(n, p)| prose(sizes, p.rtl).child(p.element(keys.map(|(scope, block)| scope.key(block, n)), t.muted, FontWeight::NORMAL, sizes.body, sizes.line, t))))
}

/// A code block: the chip header (language, Copy), then the lines, which scroll sideways.
fn code(id: BlockId<'_>, model: &CodeModel, sizes: RichSizes, t: &Waffle) -> Div {
    let copy = model.copy.clone();
    let header = div()
        .flex()
        .items_center()
        .justify_between()
        .pl(px(12.0))
        .pr(px(8.0))
        .py(px(4.0))
        .bg(t.chip)
        .text_size(px(12.0))
        .text_color(t.muted)
        .child(div().font_family(face::MONO).child(model.lang.clone()))
        .child(
            button(format!("{}-{}-copy", id.reply, id.index), COPY, None, Look::Text, t)
                .h(px(24.0))
                .px(px(8.0))
                .rounded(px(4.0))
                .text_size(px(12.0))
                .font_weight(FontWeight::NORMAL)
                .on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(copy.to_string()))),
        );
    let fade = linear_gradient(90.0, linear_color_stop(t.paper.opacity(0.0), 0.0), linear_color_stop(t.paper, 1.0));
    let lines = div()
        .id(id.element())
        .overflow_x_scroll()
        .px(px(12.0))
        .py(px(10.0))
        .font_family(face::MONO)
        .text_size(px(sizes.code()))
        .line_height(px(20.0))
        .text_color(t.ink)
        .child(div().flex().flex_col().children(model.lines.iter().enumerate().map(|(n, line)| {
            let row = div().h(px(20.0)).whitespace_nowrap();
            match id.scope {
                Some(scope) => row.child(Selectable::new(scope.key(id.index, n), line.clone(), StyledText::new(line.clone()), highlight(t))),
                None => row.child(line.clone()),
            }
        })));
    div()
        .flex()
        .flex_col()
        .border_w(1.0)
        .border_color(t.rule)
        .rounded(px(6.0))
        .overflow_hidden()
        .child(header)
        .child(div().relative().child(lines).child(div().absolute().top_0().bottom_0().right_0().w(px(24.0)).bg(fade)))
}

fn rule(t: &Waffle) -> Div {
    div().h(px(1.0)).bg(t.rule)
}

// ---------- right-to-left text ----------

/// The right-to-left mark: put first on each line so its base direction is right to left
/// whatever word starts it (the shaper takes a line's direction from its first strong letter).
const RLM: &str = "\u{200F}";

/// A right-to-left paragraph: broken into lines in logical order at the width it is given
/// (words measured with the window's text system), each line shaped on its own (so the
/// shaper orders its runs, UAX #9 style) and drawn flush right.
pub struct RtlText {
    text: SharedString,
    runs: Vec<TextRun>,
    size: Pixels,
    line: Pixels,
}

/// The runs of `runs` (covering a whole text) for the bytes `range` of it.
fn slice_runs(runs: &[TextRun], range: Range<usize>) -> Vec<TextRun> {
    let mut out = Vec::new();
    let mut at = 0;
    for run in runs {
        let (start, end) = (at.max(range.start), (at + run.len).min(range.end));
        if start < end {
            out.push(TextRun { len: end - start, ..run.clone() });
        }
        at += run.len;
    }
    out
}

/// Where `text` breaks into lines no wider than `width`: each line's byte range, trailing
/// spaces dropped. `measure` gives a stretch's width.
pub fn break_lines(text: &str, width: f32, mut measure: impl FnMut(Range<usize>) -> f32) -> Vec<Range<usize>> {
    let mut lines = Vec::new();
    let mut start = 0;
    for hard in text.split('\n') {
        let end_of_hard = start + hard.len();
        let mut line_start = start;
        let mut line_end = start;
        let mut filled = 0.0;
        let mut at = start;
        while at < end_of_hard {
            let word_end = text[at..end_of_hard].find(' ').map_or(end_of_hard, |i| at + i);
            let next = text[word_end..end_of_hard].bytes().take_while(|&b| b == b' ').count() + word_end;
            let word = measure(at..word_end);
            if line_end > line_start && filled + word > width {
                lines.push(line_start..line_end);
                line_start = at;
                filled = 0.0;
            }
            filled += word + if next > word_end { measure(word_end..next) } else { 0.0 };
            line_end = word_end;
            at = next;
        }
        lines.push(line_start..line_end);
        start = end_of_hard + 1;
    }
    lines
}

/// What [`RtlText`] laid out: its lines, shaped.
type RtlLines = Rc<RefCell<Vec<ShapedLine>>>;

impl Element for RtlText {
    type RequestLayoutState = RtlLines;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        _: &mut App,
    ) -> (LayoutId, RtlLines) {
        let lines: RtlLines = Rc::default();
        let (text, runs, font_size, line) = (self.text.clone(), self.runs.clone(), self.size, self.line);
        let laid = Rc::clone(&lines);
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        let layout = window.request_measured_layout(style, move |known, available, window, _| {
            let width = known.width.unwrap_or(match available.width {
                AvailableSpace::Definite(width) => width,
                AvailableSpace::MinContent => px(0.0),
                AvailableSpace::MaxContent => Pixels::MAX,
            });
            let system = window.text_system().clone();
            let ranges = break_lines(&text, f32::from(width), |range| {
                let runs = slice_runs(&runs, range.clone());
                f32::from(system.layout_line(&text[range], font_size, &runs, None).width)
            });
            let shaped: Vec<ShapedLine> = ranges
                .into_iter()
                .map(|range| {
                    let mut runs = slice_runs(&runs, range.clone());
                    match runs.first_mut() {
                        Some(first) => first.len += RLM.len(),
                        None => return system.shape_line(SharedString::default(), font_size, &[], None),
                    }
                    let shown = SharedString::from(format!("{RLM}{}", &text[range]));
                    system.shape_line(shown, font_size, &runs, None)
                })
                .collect();
            let widest = shaped.iter().map(ShapedLine::width).fold(px(0.0), Pixels::max);
            let size = size(known.width.unwrap_or(widest), line * shaped.len().max(1) as f32);
            *laid.borrow_mut() = shaped;
            size
        });
        (layout, lines)
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut RtlLines, _: &mut Window, _: &mut App) {}

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        lines: &mut RtlLines,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        for (index, line) in lines.borrow().iter().enumerate() {
            let origin = point(bounds.origin.x, bounds.origin.y + self.line * index as f32);
            let width = Some(bounds.size.width);
            // Nothing to do if painting fails: the line is simply not drawn this frame.
            line.paint_background(origin, self.line, TextAlign::Right, width, window, cx).ok();
            line.paint(origin, self.line, TextAlign::Right, width, window, cx).ok();
        }
    }
}

/// Names a block on screen: the reply's id and the block's index in it.
#[derive(Clone, Copy, Debug)]
pub struct BlockId<'a> {
    /// The reply, unique among the replies on screen.
    pub reply: &'a SharedString,
    /// The block's index in the reply.
    pub index: usize,
    /// Where the reply reads among the selectable text, when its text can be selected.
    pub scope: Option<Scope>,
}

impl BlockId<'_> {
    /// The id of what scrolls inside the block.
    pub fn element(self) -> ElementId {
        ElementId::NamedInteger(self.reply.clone(), self.index as u64)
    }
}

/// One block drawn.
pub fn block(id: BlockId<'_>, model: &BlockModel, sizes: RichSizes, window: &Window, t: &Waffle) -> AnyElement {
    let keys = id.scope.map(|scope| (scope, id.index));
    let key = id.scope.map(|scope| scope.key(id.index, 0));
    match model {
        BlockModel::Paragraph(p) => paragraph(p, key, sizes, t).into_any_element(),
        BlockModel::Heading(level, p) => heading(*level, p, key, sizes, t).into_any_element(),
        BlockModel::List(items) => list(items, keys, sizes.gap, sizes, t).into_any_element(),
        BlockModel::Quote(paragraphs) => quote(paragraphs, keys, sizes, t).into_any_element(),
        BlockModel::Code(c) => code(id, c, sizes, t).into_any_element(),
        BlockModel::Table(model) => table::table(id.element(), keys, model, sizes, window, t).into_any_element(),
        BlockModel::Rule => rule(t).into_any_element(),
    }
}

/// A reply's blocks drawn, for the turn's column to lay out with its own gap. `reply` names
/// the reply (unique among the replies on screen).
pub fn blocks<'a>(
    reply: &'a SharedString,
    scope: Option<Scope>,
    model: &'a RichModel,
    sizes: RichSizes,
    window: &'a Window,
    t: &'a Waffle,
) -> impl Iterator<Item = AnyElement> + 'a {
    let mut at = model.blocks.iter().enumerate().peekable();
    std::iter::from_fn(move || {
        let (index, b) = at.next()?;
        // A bold label with its list under it is one tight group.
        if let (BlockModel::Paragraph(label), Some((_, BlockModel::List(items)))) = (b, at.peek()) {
            if label.is_label() {
                at.next();
                return Some(labelled(label, items, scope.map(|scope| (scope, index)), sizes, t).into_any_element());
            }
        }
        Some(block(BlockId { reply, index, scope }, b, sizes, window, t))
    })
}

/// A bold label and its list, [`LABELLED_GAP`] apart.
fn labelled(label: &Paragraph, items: &[ItemModel], keys: Option<(Scope, usize)>, sizes: RichSizes, t: &Waffle) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(LABELLED_GAP))
        .child(paragraph(label, keys.map(|(scope, block)| scope.key(block, 0)), sizes, t))
        .child(list(items, keys.map(|(scope, block)| (scope, block + 1)), LABELLED_GAP, sizes, t))
}

/// A Markdown file in the preview's reading column: Waffle type at 15/24, serif headings (40,
/// 26, then 20), bullets as a faint "·", and the reply's own blocks for code, quotes and
/// tables. `reading` names it (unique on screen).
pub fn reading(reading: &SharedString, model: &RichModel, window: &Window, t: &Waffle) -> Div {
    let sizes = RichSizes { compact: false, body: 15.0, line: 24.0, gap: 14.0 };
    let serif = |level: u8, p: &Paragraph| {
        let (size, line) = match level {
            1 => (40.0, 44.0),
            2 => (26.0, 30.0),
            _ => (20.0, 26.0),
        };
        div()
            .when(level > 1, |d| d.mt(px(8.0)))
            .font_family(face::SERIF)
            .text_size(px(size))
            .line_height(px(line))
            .child(p.element(None, t.ink, FontWeight::NORMAL, size, line, t))
    };
    let bullets = |items: &[ItemModel]| {
        div().flex().flex_col().gap(px(14.0)).children(items.iter().map(|item| {
            let mark = match (item.task, item.marker.as_ref()) {
                (Some(done), _) => if done { "☑" } else { "☐" }.into(),
                (None, "•") => SharedString::new_static("·"),
                (None, other) => SharedString::from(other.to_owned()),
            };
            div()
                .flex()
                .gap(px(10.0))
                .pl(px(f32::from(item.depth) * 22.0))
                .text_size(px(sizes.body))
                .line_height(px(sizes.line))
                .child(div().flex_none().text_color(t.faint).child(mark))
                .child(div().flex_1().min_w_0().child(item.text.element(None, t.ink, FontWeight::NORMAL, sizes.body, sizes.line, t)))
        }))
    };
    div().flex().flex_col().gap(px(sizes.gap)).children(model.blocks.iter().enumerate().map(|(index, b)| match b {
        BlockModel::Heading(level, p) => serif(*level, p).into_any_element(),
        BlockModel::Paragraph(p) => paragraph(p, None, sizes, t).into_any_element(),
        BlockModel::List(items) => bullets(items).into_any_element(),
        other => block(BlockId { reply: reading, index, scope: None }, other, sizes, window, t),
    }))
}

/// A reply's blocks in a column, `sizes.gap` apart.
pub fn column(reply: &SharedString, scope: Option<Scope>, model: &RichModel, sizes: RichSizes, window: &Window, t: &Waffle) -> Div {
    div().flex().flex_col().gap(px(sizes.gap)).children(blocks(reply, scope, model, sizes, window, t))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blocks(source: &str) -> Vec<BlockModel> {
        RichModel::new(&Document::parse(source)).blocks().to_vec()
    }

    #[test]
    fn a_line_that_is_all_bold_labels_the_list_under_it() {
        let model = blocks("**Bugs**\n1. one\n2. two\n\nOne **bold** word in a line\n\n**Not a label** but more");
        let label = |block: &BlockModel| matches!(block, BlockModel::Paragraph(p) if p.is_label());
        assert!(label(&model[0]) && matches!(model[1], BlockModel::List(_)));
        assert!(!label(&model[2]), "a line with plain words is not a label");
        assert!(!label(&model[3]), "bold then plain words is not a label");
    }
}
