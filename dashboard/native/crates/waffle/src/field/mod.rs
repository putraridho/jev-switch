//! The one-line text field (the Settings search, Chat's folder and session search): typing,
//! the caret and selection, the clipboard, and input methods through GPUI's input handler.
//! The text and its edits live in [`buffer::Buffer`]; this is the view and the platform glue.
//! The caller draws the box around it and listens for [`FieldEvent`]s.

pub mod area;
pub mod buffer;
pub mod edit;
pub mod lines;
mod mask;
mod paint;

use std::ops::Range;

use gpui::{
    div, point, prelude::*, relative, App, Bounds, ClipboardItem, Context, CursorStyle,
    ElementId, ElementInputHandler, Entity, EntityInputHandler, EventEmitter, FocusHandle, Focusable,
    GlobalElementId, KeyBinding, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, PaintQuad, Pixels, Point,
    ShapedLine, SharedString, Style, UTF16Selection, Window,
};
use crate::zoom::px;

use crate::theme::{Mode, Waffle};
use buffer::Buffer;

#[allow(clippy::disallowed_types, missing_docs)]
mod keys {
    use gpui::actions;

    actions!(
        waffle_field,
        [Backspace, Delete, Left, Right, SelectLeft, SelectRight, SelectAll, Home, End, Paste, Cut, Copy, Submit, Escape]
    );
}
use keys::*;

/// The key context of a text field.
pub const CONTEXT: &str = "WaffleField";

/// Binds the text field's keys (⌘ on macOS, Ctrl elsewhere).
pub fn bind_keys(cx: &mut App) {
    area::bind_keys(cx);
    let c = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, c),
        KeyBinding::new("delete", Delete, c),
        KeyBinding::new("left", Left, c),
        KeyBinding::new("right", Right, c),
        KeyBinding::new("shift-left", SelectLeft, c),
        KeyBinding::new("shift-right", SelectRight, c),
        KeyBinding::new(crate::secondary!("a"), SelectAll, c),
        KeyBinding::new("home", Home, c),
        KeyBinding::new("end", End, c),
        KeyBinding::new(crate::secondary!("v"), Paste, c),
        KeyBinding::new(crate::secondary!("x"), Cut, c),
        KeyBinding::new(crate::secondary!("c"), Copy, c),
        KeyBinding::new("enter", Submit, c),
        KeyBinding::new("escape", Escape, c),
    ]);
}

/// What a field tells its owner.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FieldEvent {
    /// The text changed.
    Changed,
    /// Enter.
    Submit,
    /// Escape.
    Escape,
}

/// A one-line text field.
pub struct TextField {
    focus: FocusHandle,
    buffer: Buffer,
    placeholder: SharedString,
    mode: Option<Mode>,
    line: Option<ShapedLine>,
    bounds: Option<Bounds<Pixels>>,
    selecting: bool,
    masked: bool,
}

impl EventEmitter<FieldEvent> for TextField {}

impl Focusable for TextField {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TextField {
    /// An empty field showing `placeholder`, in `mode` (else the window's).
    pub fn new(placeholder: impl Into<SharedString>, mode: Option<Mode>, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            buffer: Buffer::default(),
            placeholder: placeholder.into(),
            mode,
            line: None,
            bounds: None,
            selecting: false,
            masked: false,
        }
    }

    /// Shows every character as a bullet and refuses to copy or cut (for keys and passwords).
    /// The text itself is untouched; [`Self::text`] still returns what was typed.
    pub fn set_masked(&mut self, masked: bool, cx: &mut Context<Self>) {
        if self.masked != masked {
            self.masked = masked;
            cx.notify();
        }
    }

    /// What is drawn: the text, or a bullet per character when masked.
    fn shown_text(&self) -> String {
        if self.masked {
            mask::bullets(self.buffer.text())
        } else {
            self.buffer.text().to_owned()
        }
    }

    /// Where `offset` of the text lands in what is drawn.
    fn shown_index(&self, offset: usize) -> usize {
        if self.masked {
            mask::shown_offset(self.buffer.text(), offset)
        } else {
            offset
        }
    }

    /// The offset in the text of `index` in what is drawn.
    fn text_index(&self, index: usize) -> usize {
        if self.masked {
            mask::text_offset(self.buffer.text(), index)
        } else {
            index
        }
    }

    /// The text.
    pub fn text(&self) -> &str {
        self.buffer.text()
    }

    /// Replaces the text (emits [`FieldEvent::Changed`] when it differs).
    pub fn set_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.buffer.text() != text {
            self.buffer.set(text);
            self.changed(window, cx);
        }
    }

    /// The light or dark it draws in (`None`: the window's).
    pub fn set_mode(&mut self, mode: Option<Mode>) {
        self.mode = mode;
    }

    fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.notify_text_input_changed(&self.focus);
        cx.emit(FieldEvent::Changed);
        cx.notify();
    }

    fn moved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn edit(&mut self, window: &mut Window, cx: &mut Context<Self>, edit: impl FnOnce(&mut Buffer) -> bool) {
        if edit(&mut self.buffer) {
            self.changed(window, cx);
        }
    }

    fn step(&mut self, window: &mut Window, cx: &mut Context<Self>, step: impl FnOnce(&mut Buffer)) {
        step(&mut self.buffer);
        self.moved(window, cx);
    }

    fn index_at(&self, position: Point<Pixels>) -> usize {
        match (&self.bounds, &self.line) {
            (Some(bounds), Some(line)) if !self.buffer.text().is_empty() => {
                if position.y < bounds.top() {
                    0
                } else if position.y > bounds.bottom() {
                    self.buffer.text().len()
                } else {
                    self.text_index(line.closest_index_for_x(position.x - bounds.left()))
                }
            }
            _ => 0,
        }
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.selecting = true;
        window.focus(&self.focus, cx);
        let at = self.index_at(event.position);
        self.step(window, cx, |b| if event.modifiers.shift { b.select_to(at) } else { b.move_to(at) });
    }

    fn mouse_move(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.selecting {
            let at = self.index_at(event.position);
            self.step(window, cx, |b| b.select_to(at));
        }
    }

    fn copy_selection(&self, cx: &mut App) -> bool {
        if self.masked {
            return false;
        }
        let selected = self.buffer.selection_text();
        if !selected.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(selected.to_owned()));
        }
        !selected.is_empty()
    }
}

impl EntityInputHandler for TextField {
    fn text_for_range(&mut self, range: Range<usize>, actual: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        let range = self.buffer.from_utf16(&range);
        actual.replace(self.buffer.range_to_utf16(&range));
        Some(self.buffer.text()[range].to_owned())
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        Some(UTF16Selection { range: self.buffer.range_to_utf16(&self.buffer.selected()), reversed: self.buffer.reversed() })
    }

    fn set_selected_text_range(&mut self, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.step(window, cx, |b| b.select_utf16(&range));
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.buffer.text().encode_utf16().count())
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.buffer.marked().map(|range| self.buffer.range_to_utf16(&range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.buffer.unmark();
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }

    fn replace_text_in_range(&mut self, range: Option<Range<usize>>, new: &str, window: &mut Window, cx: &mut Context<Self>) {
        let range = range.map(|r| self.buffer.from_utf16(&r));
        self.edit(window, cx, |b| {
            b.replace(range, new);
            true
        });
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new: &str,
        selected: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range.map(|r| self.buffer.from_utf16(&r));
        self.edit(window, cx, |b| {
            b.replace_and_mark(range, new, selected);
            true
        });
    }

    fn bounds_for_range(&mut self, range: Range<usize>, bounds: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        let line = self.line.as_ref()?;
        if line.text.as_str() != self.shown_text() {
            return None;
        }
        let range = self.buffer.from_utf16(&range);
        Some(Bounds::from_corners(
            point(bounds.left() + line.x_for_index(self.shown_index(range.start)), bounds.top()),
            point(bounds.left() + line.x_for_index(self.shown_index(range.end)), bounds.bottom()),
        ))
    }

    fn character_index_for_point(&mut self, at: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        let local = self.bounds?.localize(&at)?;
        let line = self.line.as_ref()?;
        if line.text.as_str() != self.shown_text() {
            return None;
        }
        Some(self.buffer.to_utf16(self.text_index(line.closest_index_for_x(local.x))))
    }
}

impl Render for TextField {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("waffle-field")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .flex()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(|f, _: &Backspace, w, cx| f.edit(w, cx, Buffer::backspace)))
            .on_action(cx.listener(|f, _: &Delete, w, cx| f.edit(w, cx, Buffer::delete)))
            .on_action(cx.listener(|f, _: &Left, w, cx| f.step(w, cx, Buffer::left)))
            .on_action(cx.listener(|f, _: &Right, w, cx| f.step(w, cx, Buffer::right)))
            .on_action(cx.listener(|f, _: &SelectLeft, w, cx| f.step(w, cx, |b| b.select_to(b.previous(b.caret())))))
            .on_action(cx.listener(|f, _: &SelectRight, w, cx| f.step(w, cx, |b| b.select_to(b.next(b.caret())))))
            .on_action(cx.listener(|f, _: &SelectAll, w, cx| f.step(w, cx, Buffer::select_all)))
            .on_action(cx.listener(|f, _: &Home, w, cx| f.step(w, cx, |b| b.move_to(0))))
            .on_action(cx.listener(|f, _: &End, w, cx| f.step(w, cx, |b| b.move_to(b.text().len()))))
            .on_action(cx.listener(|f, _: &Copy, _, cx| {
                f.copy_selection(cx);
            }))
            .on_action(cx.listener(|f, _: &Cut, w, cx| {
                if f.copy_selection(cx) {
                    f.edit(w, cx, |b| {
                        b.replace(None, "");
                        true
                    });
                }
            }))
            .on_action(cx.listener(|f, _: &Paste, w, cx| {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    f.edit(w, cx, |b| {
                        b.replace(None, &text);
                        true
                    });
                }
            }))
            .on_action(cx.listener(|_, _: &Submit, _, cx| cx.emit(FieldEvent::Submit)))
            .on_action(cx.listener(|_, _: &Escape, _, cx| cx.emit(FieldEvent::Escape)))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(|f, _, _, _| f.selecting = false))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|f, _, _, _| f.selecting = false))
            .on_mouse_move(cx.listener(Self::mouse_move))
            .child(Line { field: cx.entity() })
    }
}

/// The field's text, caret and selection, painted in one shaped line.
struct Line {
    field: Entity<TextField>,
}

/// What prepaint shaped for paint.
struct Shaped {
    line: Option<ShapedLine>,
    caret: Option<PaintQuad>,
    selection: Option<PaintQuad>,
}

impl Element for Line {
    type RequestLayoutState = ();
    type PrepaintState = Shaped;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&gpui::InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Shaped {
        let field = self.field.read(cx);
        let t = Waffle::for_window(field.mode, window);
        let style = window.text_style();
        let empty = field.buffer.text().is_empty();
        let shown: SharedString = if empty { field.placeholder.clone() } else { field.shown_text().into() };
        let marked = if empty || field.masked { None } else { field.buffer.marked() };
        let runs = paint::runs(shown.len(), marked, if empty { t.faint } else { t.ink }, style.font());
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line = window.text_system().shape_line(shown, font_size, &runs, None);
        let selected = field.buffer.selected();
        let (caret, selection) = if empty || selected.is_empty() {
            let x = if empty { px(0.0) } else { line.x_for_index(field.shown_index(field.buffer.caret())) };
            (Some(paint::caret(point(bounds.left() + x, bounds.top()), bounds.size.height, &t)), None)
        } else {
            let corners = Bounds::from_corners(
                point(bounds.left() + line.x_for_index(field.shown_index(selected.start)), bounds.top()),
                point(bounds.left() + line.x_for_index(field.shown_index(selected.end)), bounds.bottom()),
            );
            (None, Some(paint::selection(corners, &t)))
        };
        Shaped { line: Some(line), caret, selection }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        shaped: &mut Shaped,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.field.read(cx).focus.clone();
        window.handle_input(&focus, ElementInputHandler::new(bounds, self.field.clone()), cx);
        if let Some(selection) = shaped.selection.take() {
            window.paint_quad(selection);
        }
        let Some(line) = shaped.line.take() else { return };
        // Painting a shaped line only fails when the glyph atlas is full; the next frame retries.
        line.paint(bounds.origin, window.line_height(), gpui::TextAlign::Left, None, window, cx).ok();
        if focus.is_focused(window) {
            if let Some(caret) = shaped.caret.take() {
                window.paint_quad(caret);
            }
        }
        self.field.update(cx, |field, _| {
            field.line = Some(line);
            field.bounds = Some(bounds);
        });
    }
}

