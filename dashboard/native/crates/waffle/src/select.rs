//! Text a person can select with the mouse and copy, as in a web page: drag across it, double
//! click a word, triple click a paragraph, and ⌘C (Ctrl C elsewhere) copies what is marked.
//!
//! [`Selectable`] draws a [`StyledText`] and takes part in one selection shared by the whole
//! app ([`Selection`]), so a drag can run from one paragraph into the next. Each piece of text
//! names itself with a [`SelKey`]; keys order the pieces the way they read, so the selection
//! is every piece between where the drag began and where it is now. [`install`] adds the copy
//! key once, at start-up.

use std::collections::BTreeMap;
use std::ops::Range;
use std::rc::Rc;

use gpui::{
    fill, point, prelude::*, px, size, App, Bounds, ClipboardItem, CursorStyle, DispatchPhase, ElementId, Global,
    GlobalElementId, Hitbox, HitboxBehavior, Hsla, InspectorElementId, LayoutId, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, SharedString, StyledText, TextLayout, Window,
};

/// Where a piece of selectable text sits in reading order: the pane it is in, the part of the
/// pane (a turn's message or reply), the block in that part and the line or item in the block.
/// A selection never runs from one pane into another.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct SelKey {
    /// The pane.
    pub pane: u32,
    /// The part of the pane, in reading order.
    pub scope: u64,
    /// The block in the part.
    pub block: u32,
    /// The line or item in the block.
    pub item: u32,
}

/// A part of a pane, which hands out the keys of its blocks.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Scope {
    /// The pane.
    pub pane: u32,
    /// The part, in reading order.
    pub order: u64,
}

impl Scope {
    /// The key of `item` in `block`.
    pub fn key(self, block: usize, item: usize) -> SelKey {
        SelKey { pane: self.pane, scope: self.order, block: clamp(block), item: clamp(item) }
    }
}

impl SelKey {
    /// Set on the item of a table cell, which then holds its row and column.
    const CELL: u32 = 1 << 31;
    /// Columns a table cell's item has room for.
    const COLUMNS: u32 = 1 << 12;

    /// The row of a table cell's key, `None` for any other piece.
    fn row(self) -> Option<u32> {
        (self.item & Self::CELL != 0).then_some((self.item & !Self::CELL) / Self::COLUMNS)
    }
}

impl Scope {
    /// The key of the cell at `row` and `column` of the table `block`.
    pub fn cell(self, block: usize, row: usize, column: usize) -> SelKey {
        let item = clamp(row).saturating_mul(SelKey::COLUMNS).saturating_add(clamp(column).min(SelKey::COLUMNS - 1));
        SelKey { pane: self.pane, scope: self.order, block: clamp(block), item: item.min(!SelKey::CELL) | SelKey::CELL }
    }
}

fn clamp(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// A place in the text: a piece and a byte offset in it.
type Spot = (SelKey, usize);

/// How many pieces of text the selection remembers before it forgets the ones out of it.
const REMEMBERED: usize = 20_000;

/// The one selection, and the text of every piece drawn since it began, so a selection that
/// scrolled out of sight still copies whole.
#[derive(Debug, Default)]
pub struct Selection {
    anchor: Option<Spot>,
    head: Option<Spot>,
    dragging: bool,
    /// Where a press on a link landed, to open it when the button comes up in the same place.
    pressed: Option<Spot>,
    texts: BTreeMap<SelKey, SharedString>,
}

impl Selection {
    /// Remembers what `key` says, as it is drawn.
    pub fn remember(&mut self, key: SelKey, text: &SharedString) {
        if self.texts.len() >= REMEMBERED && !self.texts.contains_key(&key) {
            let kept = self.ends();
            self.texts.retain(|k, _| kept.is_some_and(|(start, end)| *k >= start.0 && *k <= end.0));
        }
        if self.texts.get(&key) != Some(text) {
            self.texts.insert(key, text.clone());
        }
    }

    /// Starts a selection at `at`, empty.
    pub fn begin(&mut self, at: Spot) {
        self.anchor = Some(at);
        self.head = Some(at);
        self.dragging = true;
    }

    /// Moves the selection's moving end to `at`, within the pane it began in.
    pub fn extend(&mut self, at: Spot) {
        if self.anchor.is_some_and(|(anchor, _)| anchor.pane == at.0.pane) {
            self.head = Some(at);
        }
    }

    /// Selects `range` of `key` (a word, or the whole piece).
    pub fn select(&mut self, key: SelKey, range: Range<usize>) {
        self.anchor = Some((key, range.start));
        self.head = Some((key, range.end));
        self.dragging = false;
    }

    /// The button came up: the drag is over.
    pub fn release(&mut self) {
        self.dragging = false;
    }

    /// Whether a drag is under way.
    pub fn dragging(&self) -> bool {
        self.dragging
    }

    /// Selects nothing.
    pub fn clear(&mut self) {
        self.anchor = None;
        self.head = None;
        self.dragging = false;
    }

    /// The selection's start and end in reading order, when it marks anything.
    fn ends(&self) -> Option<(Spot, Spot)> {
        let (a, h) = (self.anchor?, self.head?);
        let (start, end) = if a <= h { (a, h) } else { (h, a) };
        (start != end).then_some((start, end))
    }

    /// The bytes of `key`'s text that are selected, `len` bytes long, if any.
    pub fn range_in(&self, key: SelKey, len: usize) -> Option<Range<usize>> {
        let (start, end) = self.ends()?;
        if key < start.0 || key > end.0 {
            return None;
        }
        let from = if key == start.0 { start.1.min(len) } else { 0 };
        let to = if key == end.0 { end.1.min(len) } else { len };
        (from < to).then_some(from..to)
    }

    /// The selected text: pieces of one block on their own lines, blocks a blank line apart.
    pub fn text(&self) -> Option<String> {
        let (start, end) = self.ends()?;
        let mut out = String::new();
        let mut last: Option<SelKey> = None;
        for (key, text) in self.texts.range(start.0..=end.0) {
            let Some(range) = self.range_in(*key, text.len()) else { continue };
            let Some(part) = text.get(range) else { continue };
            if let Some(last) = last {
                let same_block = (last.scope, last.block) == (key.scope, key.block);
                let same_row = last.row().is_some() && last.row() == key.row();
                out.push_str(if same_block && same_row { "\t" } else if same_block { "\n" } else { "\n\n" });
            }
            out.push_str(part);
            last = Some(*key);
        }
        (!out.is_empty()).then_some(out)
    }
}

/// The word around byte `at` of `text`: letters, digits and `_`, or the run of other
/// characters `at` falls in.
pub fn word_at(text: &str, at: usize) -> Range<usize> {
    let at = at.min(text.len());
    let class = |c: char| if c.is_alphanumeric() || c == '_' { 0 } else if c.is_whitespace() { 1 } else { 2 };
    let Some(here) = text[at..].chars().next().or_else(|| text[..at].chars().next_back()) else { return at..at };
    let kind = class(here);
    let start = text[..at].char_indices().rev().take_while(|(_, c)| class(*c) == kind).last().map_or(at, |(i, _)| i);
    let end = text[at..].char_indices().find(|(_, c)| class(*c) != kind).map_or(text.len(), |(i, _)| at + i);
    start..end
}

/// The app's selection.
#[derive(Default)]
struct Shared(Selection);

impl Global for Shared {}

/// The app's selection, to read or change.
pub fn selection(cx: &mut App) -> &mut Selection {
    &mut cx.default_global::<Shared>().0
}

/// Adds ⌘C (Ctrl C elsewhere): when text is selected, it is copied, before a focused field
/// copies its own (empty) selection.
pub fn install(cx: &mut App) {
    cx.intercept_keystrokes(|event, _, cx| {
        let k = &event.keystroke;
        let secondary = if cfg!(target_os = "macos") { k.modifiers.platform && !k.modifiers.control } else { k.modifiers.control && !k.modifiers.platform };
        if k.key == "c" && secondary && !k.modifiers.alt && !k.modifiers.shift {
            if let Some(text) = selection(cx).text() {
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                cx.stop_propagation();
            }
        }
    })
    .detach();
}

/// Opens a link of selectable text: given which of its ranges was clicked.
pub type OnLink = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// Text a person can select: drag, double click a word, triple click the whole piece.
pub struct Selectable {
    key: SelKey,
    text: StyledText,
    whole: SharedString,
    highlight: Hsla,
    links: Vec<Range<usize>>,
    on_link: Option<OnLink>,
}

impl Selectable {
    /// `text` (the same string as `whole`) as the piece `key`, marked in `highlight` when
    /// selected.
    pub fn new(key: SelKey, whole: SharedString, text: StyledText, highlight: Hsla) -> Self {
        Self { key, text, whole, highlight, links: Vec::new(), on_link: None }
    }

    /// Ranges that open something when clicked (not dragged), with what opens them.
    pub fn links(mut self, ranges: Vec<Range<usize>>, on_link: OnLink) -> Self {
        self.links = ranges;
        self.on_link = Some(on_link);
        self
    }
}

/// The byte offset of `at` in `layout`, wherever it falls.
fn offset(layout: &TextLayout, at: gpui::Point<Pixels>) -> usize {
    layout.index_for_position(at).unwrap_or_else(|nearest| nearest)
}

/// The rectangles that mark `range` of `layout`, laid out in `bounds`.
fn marks(layout: &TextLayout, bounds: Bounds<Pixels>, range: &Range<usize>, len: usize) -> Vec<Bounds<Pixels>> {
    let line = layout.line_height();
    let start = layout.position_for_index(range.start).unwrap_or(bounds.origin);
    let end = layout.position_for_index(range.end.min(len)).unwrap_or_else(|| point(bounds.right(), bounds.bottom() - line));
    if (end.y - start.y).abs() < px(0.5) {
        return vec![Bounds::new(start, size(end.x - start.x, line))];
    }
    let mut out = vec![Bounds::new(start, size(bounds.right() - start.x, line))];
    let mut y = start.y + line;
    while y + px(0.5) < end.y {
        out.push(Bounds::new(point(bounds.left(), y), size(bounds.size.width, line)));
        y += line;
    }
    out.push(Bounds::new(point(bounds.left(), end.y), size(end.x - bounds.left(), line)));
    out
}

impl Element for Selectable {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, inspector: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        self.text.request_layout(None, inspector, window, cx)
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, inspector: Option<&InspectorElementId>, bounds: Bounds<Pixels>, state: &mut (), window: &mut Window, cx: &mut App) -> Hitbox {
        self.text.prepaint(None, inspector, bounds, state, window, cx);
        selection(cx).remember(self.key, &self.whole);
        window.insert_hitbox(bounds, HitboxBehavior::Normal)
    }

    fn paint(&mut self, _: Option<&GlobalElementId>, inspector: Option<&InspectorElementId>, bounds: Bounds<Pixels>, state: &mut (), hitbox: &mut Hitbox, window: &mut Window, cx: &mut App) {
        let layout = self.text.layout().clone();
        let (key, len) = (self.key, self.whole.len());
        if let Some(range) = selection(cx).range_in(key, len) {
            for mark in marks(&layout, bounds, &range, len) {
                window.paint_quad(fill(mark, self.highlight));
            }
        }
        self.text.paint(None, inspector, bounds, state, &mut (), window, cx);

        let on_link = window.mouse_position();
        let over_link = hitbox.is_hovered(window) && layout.index_for_position(on_link).is_ok_and(|at| self.links.iter().any(|r| r.contains(&at)));
        window.set_cursor_style(if over_link { CursorStyle::PointingHand } else { CursorStyle::IBeam }, hitbox);

        // A left press anywhere clears the selection first; a press on this text then starts
        // a new one (capture runs before bubble).
        window.on_mouse_event(|event: &MouseDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture && event.button == MouseButton::Left && selection(cx).ends().is_some() {
                selection(cx).clear();
                window.refresh();
            }
        });
        {
            let (hitbox, layout, whole) = (hitbox.clone(), layout.clone(), self.whole.clone());
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble || event.button != MouseButton::Left || !hitbox.is_hovered(window) {
                    return;
                }
                let at = offset(&layout, event.position);
                let sel = selection(cx);
                sel.pressed = Some((key, at));
                match event.click_count {
                    2 => sel.select(key, word_at(&whole, at)),
                    n if n >= 3 => sel.select(key, 0..whole.len()),
                    _ => sel.begin((key, at)),
                }
                window.refresh();
            });
        }
        {
            let (layout, top, bottom) = (layout.clone(), bounds.top(), bounds.bottom());
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble || event.pressed_button != Some(MouseButton::Left) || !selection(cx).dragging() {
                    return;
                }
                // Within the text's rows, even out in the margin beside it.
                if event.position.y >= top && event.position.y < bottom {
                    selection(cx).extend((key, offset(&layout, event.position)));
                    window.refresh();
                }
            });
        }
        {
            let (hitbox, layout, links, on_link) = (hitbox.clone(), layout, std::mem::take(&mut self.links), self.on_link.take());
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
                    return;
                }
                let sel = selection(cx);
                sel.release();
                let pressed = sel.pressed.take();
                let clicked = sel.ends().is_none();
                if let (Some(on_link), Some((at_key, at)), true) = (on_link.as_ref(), pressed, clicked && hitbox.is_hovered(window)) {
                    let up = offset(&layout, event.position);
                    if at_key == key {
                        if let Some(n) = links.iter().position(|r| r.contains(&at) && r.contains(&up)) {
                            on_link(n, window, cx);
                        }
                    }
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(block: u32, item: u32) -> SelKey {
        SelKey { pane: 1, scope: 4, block, item }
    }

    fn with(texts: &[(SelKey, &str)]) -> Selection {
        let mut s = Selection::default();
        for (k, t) in texts {
            s.remember(*k, &SharedString::from(t.to_string()));
        }
        s
    }

    #[test]
    fn a_drag_within_one_piece_copies_that_stretch() {
        let mut s = with(&[(key(0, 0), "hello world")]);
        s.begin((key(0, 0), 6));
        s.extend((key(0, 0), 11));
        assert_eq!(s.text().as_deref(), Some("world"));
        assert_eq!(s.range_in(key(0, 0), 11), Some(6..11));
    }

    #[test]
    fn a_backward_drag_across_blocks_reads_in_order() {
        let mut s = with(&[(key(0, 0), "first para"), (key(1, 0), "item a"), (key(1, 1), "item b"), (key(2, 0), "last")]);
        s.begin((key(2, 0), 2));
        s.extend((key(0, 0), 6));
        assert_eq!(s.text().as_deref(), Some("para\n\nitem a\nitem b\n\nla"));
        assert_eq!(s.range_in(key(1, 0), 6), Some(0..6));
        assert_eq!(s.range_in(key(3, 0), 4), None);
    }

    #[test]
    fn table_cells_read_across_by_tab_and_down_by_line() {
        let scope = Scope { pane: 1, order: 0 };
        let cells = [(scope.cell(0, 0, 0), "a"), (scope.cell(0, 0, 1), "b"), (scope.cell(0, 1, 0), "c"), (scope.cell(0, 1, 1), "d")];
        let mut s = Selection::default();
        for (key, text) in cells {
            s.remember(key, &text.into());
        }
        s.select(scope.cell(0, 0, 0), 0..0);
        s.extend((scope.cell(0, 1, 1), 1));
        assert_eq!(s.text().as_deref(), Some("a\tb\nc\td"));
    }

    #[test]
    fn a_click_selects_nothing_and_another_pane_is_out_of_reach() {
        let mut s = with(&[(key(0, 0), "abc")]);
        s.begin((key(0, 0), 1));
        assert_eq!(s.text(), None);
        s.extend((SelKey { pane: 2, ..key(0, 0) }, 0));
        assert_eq!(s.text(), None, "the head stays in the pane the drag began in");
    }

    #[test]
    fn words_are_letters_digits_and_underscores() {
        let t = "let foo_bar = 42;";
        assert_eq!(&t[word_at(t, 5)], "foo_bar");
        assert_eq!(&t[word_at(t, 14)], "42");
        assert_eq!(&t[word_at(t, 3)], " ");
        assert_eq!(word_at("", 0), 0..0);
        assert_eq!(&"héllo wörld"[word_at("héllo wörld", 8)], "wörld");
    }
}
