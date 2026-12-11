//! Menus. Choosing one of a few: the select field that opens a menu, and the menu's rows. A
//! row is the design's picker row: the chosen one has a fill, a bold name and an ink ✓ on the
//! right (no check column on the left). Rows touch, so moving down the list never passes
//! through a strip that belongs to no row.
//!
//! Acting on something: [`ActionMenu`], the row ⋯ menu ("Dialog & menu · wide", "Menu as
//! bottom sheet · compact"): a popover under its trigger from medium up, a bottom sheet at
//! compact, driven by the keyboard as well as the pointer.

use gpui::{anchored, deferred, div, prelude::*, AnimationExt, AnyElement, Div, FontWeight, SharedString, Stateful};
use crate::zoom::Borders;
use crate::zoom::px;

use crate::icon::Icon;
use crate::theme::Waffle;

/// A row's height.
const ROW: f32 = 32.0;

/// A menu under its field fades in and moves down 4 px into place.
const SELECT_ENTER: crate::motion::Enter = crate::motion::Enter::Menu { from_above: true };

/// The closed field: the value and a chevron, h 32, a faint border, r 6, `width` px wide.
pub fn select_field(id: impl Into<SharedString>, value: &str, width: f32, t: &Waffle) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .w(px(width))
        .h(px(32.0))
        .pl(px(12.0))
        .pr(px(8.0))
        .border_w(1.0)
        .border_color(t.faint)
        .rounded(px(6.0))
        .text_size(px(13.0))
        .text_color(t.ink)
        .cursor_pointer()
        .child(div().overflow_hidden().whitespace_nowrap().child(value.to_owned()))
        .child(Icon::Chev.draw(14.0, t.ink))
}

/// One choice: h 32, r 6, 13 px; the chosen one filled, bold and ticked.
pub fn menu_row(id: impl Into<SharedString>, label: &str, chosen: bool, t: &Waffle) -> Stateful<Div> {
    let hover = t.hover;
    div()
        .id(id.into())
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .h(px(ROW))
        .px(px(10.0))
        .rounded(px(6.0))
        .text_size(px(13.0))
        .text_color(t.ink)
        .cursor_pointer()
        .when(chosen, |row| row.bg(t.selected).font_weight(FontWeight::SEMIBOLD))
        .when(!chosen, |row| row.hover(move |style| style.bg(hover)))
        .child(label.to_owned())
        .when(chosen, |row| row.child(Icon::Check.draw(14.0, t.ink)))
}

/// The open menu, drawn above everything under the field it belongs to: paper, a rule border,
/// r 8, pad 4, at least `width` wide. Flat: no shadow.
pub fn menu(rows: impl IntoIterator<Item = AnyElement>, width: f32, t: &Waffle) -> impl IntoElement {
    deferred(
        anchored().snap_to_window_with_margin(px(8.0)).child(
            div()
                .mt(px(4.0))
                .min_w(px(width))
                .flex()
                .flex_col()
                .p(px(4.0))
                .bg(t.paper)
                .border_w(1.0)
                .border_color(t.rule)
                .rounded(px(8.0))
                .children(rows)
                .with_animation("select-menu-enter", SELECT_ENTER.animation(), |menu, p| {
                    menu.opacity(SELECT_ENTER.opacity(p)).relative().top(px(SELECT_ENTER.offset(p, 0.0)))
                }),
        ),
    )
    .with_priority(1)
}

// ---------- the action menu ("Dialog & menu · wide", "Menu as bottom sheet · compact") ----------

/// One line of an action menu: an item, or a rule between groups.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    /// Something to do.
    Item(Item),
    /// A rule between two groups.
    Separator,
}

/// Something an action menu offers ("Refresh", with its key `R`).
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// What it does.
    pub label: SharedString,
    /// Its single-key shortcut, shown on the right and pressed to choose it.
    pub key: Option<SharedString>,
    /// It removes or hides something: alert text.
    pub danger: bool,
}

impl Item {
    /// An item that does `label`.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self { label: label.into(), key: None, danger: false }
    }

    /// Its single-key shortcut.
    pub fn key(mut self, key: impl Into<SharedString>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Drawn in alert ("Hide provider").
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
}

impl From<Item> for Entry {
    fn from(item: Item) -> Self {
        Self::Item(item)
    }
}

/// The items of `entries`, in order, without the rules.
pub fn items(entries: &[Entry]) -> impl Iterator<Item = &Item> {
    entries.iter().filter_map(|entry| match entry {
        Entry::Item(item) => Some(item),
        Entry::Separator => None,
    })
}

/// The item whose key is `key` (case ignored), by its place among the items.
pub fn item_for_key(entries: &[Entry], key: &str) -> Option<usize> {
    items(entries).position(|item| item.key.as_ref().is_some_and(|k| k.eq_ignore_ascii_case(key)))
}

/// Which item the keyboard (or the pointer) is on: an index among `count` items. Up and Down
/// wrap around; Home and End jump. Pure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Highlight {
    count: usize,
    current: Option<usize>,
}

impl Highlight {
    /// On the first of `count` items (none when there are none).
    pub fn first_of(count: usize) -> Self {
        Self { count, current: (count > 0).then_some(0) }
    }

    /// The highlighted item.
    pub fn current(self) -> Option<usize> {
        self.current
    }

    /// The next item, after the last the first.
    pub fn next(self) -> Self {
        self.with(self.current.map_or(0, |i| (i + 1) % self.count.max(1)))
    }

    /// The previous item, before the first the last.
    pub fn previous(self) -> Self {
        self.with(self.current.map_or(self.count.saturating_sub(1), |i| (i + self.count - 1) % self.count.max(1)))
    }

    /// The first item.
    pub fn first(self) -> Self {
        self.with(0)
    }

    /// The last item.
    pub fn last(self) -> Self {
        self.with(self.count.saturating_sub(1))
    }

    /// Item `index` (ignored past the end).
    pub fn with(self, index: usize) -> Self {
        if index < self.count {
            Self { current: Some(index), ..self }
        } else {
            self
        }
    }
}

/// Closing a ⋯ menu on a press outside it without its own ⋯ opening it again. The press
/// outside is heard first (in the capture phase), so the ⋯'s click that follows would open
/// the menu that press just closed; this remembers which menu the current press closed. The
/// owner calls [`Self::began`] as any press starts in it (a capture listener on its root, which
/// is painted before the menu), [`Self::closed`] from the menu's press outside, and
/// [`Self::opens`] from the ⋯'s click.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OutsidePress<K> {
    closed: Option<K>,
}

impl<K> Default for OutsidePress<K> {
    fn default() -> Self {
        Self { closed: None }
    }
}

impl<K: Copy + PartialEq> OutsidePress<K> {
    /// A press began in the owner: whatever the last one closed is forgotten.
    pub fn began(&mut self) {
        self.closed = None;
    }

    /// This press closed `menu`.
    pub fn closed(&mut self, menu: K) {
        self.closed = Some(menu);
    }

    /// The ⋯ of `menu` was clicked while it was `open`: whether its menu opens. It closes when
    /// it was open, and stays closed when this same press closed it.
    pub fn opens(&mut self, menu: K, open: bool) -> bool {
        let just_closed = self.closed.take() == Some(menu);
        !open && !just_closed
    }
}

/// What an [`ActionMenu`] tells its owner. The owner drops the menu on either.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MenuEvent {
    /// The item at this place among the items was chosen.
    Chose(usize),
    /// Escape, Cancel, the scrim or a press outside.
    Dismissed,
}

#[allow(clippy::disallowed_types, missing_docs)]
mod keys {
    use gpui::actions;

    actions!(waffle_menu, [Next, Previous, First, Last, Choose, Dismiss]);
}
use keys::*;

/// The key context of an open action menu.
pub const CONTEXT: &str = "WaffleMenu";

/// Binds the action menu's keys that are not commands: Home, End, Space to choose, Tab to
/// close. The arrows, Enter and Escape are commands of the keymap (`flashboard-command`'s
/// catalog, group Pickers), so they can be remapped.
pub fn bind_keys(cx: &mut gpui::App) {
    let c = Some(CONTEXT);
    cx.bind_keys([
        gpui::KeyBinding::new("home", First, c),
        gpui::KeyBinding::new("end", Last, c),
        gpui::KeyBinding::new("pageup", First, c),
        gpui::KeyBinding::new("pagedown", Last, c),
        gpui::KeyBinding::new("space", Choose, c),
        gpui::KeyBinding::new("tab", Dismiss, c),
    ]);
}

/// The popover's width at medium and up.
const POPOVER_WIDTH: f32 = 280.0;
/// The gap between the trigger and the popover.
const POPOVER_GAP: f32 = 8.0;

/// A menu of actions opened from a trigger (a row's ⋯): at medium and up a 280 px popover under
/// the trigger, right edges aligned, rows 32 (it flips above when it would leave the window);
/// at compact a bottom sheet with the menu's title, rows 44 and a Cancel button. Keyboard:
/// arrows, Home, End, Enter, Escape, and each item's key. Render it as a child of the trigger,
/// which must be `relative`; it takes no room there. Focus it when it opens ([`Self::open`]).
pub struct ActionMenu {
    title: SharedString,
    entries: std::rc::Rc<[Entry]>,
    highlight: Highlight,
    focus: gpui::FocusHandle,
    mode: Option<crate::theme::Mode>,
    /// The trigger's bounds as last painted, which the popover is placed against.
    trigger: std::rc::Rc<std::cell::Cell<Option<gpui::Bounds<gpui::Pixels>>>>,
}

impl gpui::EventEmitter<MenuEvent> for ActionMenu {}

impl gpui::Focusable for ActionMenu {
    fn focus_handle(&self, _: &gpui::App) -> gpui::FocusHandle {
        self.focus.clone()
    }
}

impl ActionMenu {
    /// A menu titled `title` (the sheet shows it) offering `entries`, drawn in `mode` (else the
    /// system's), with the first item highlighted.
    pub fn new(
        title: impl Into<SharedString>,
        entries: impl Into<std::rc::Rc<[Entry]>>,
        mode: Option<crate::theme::Mode>,
        cx: &mut gpui::Context<Self>,
    ) -> Self {
        let entries = entries.into();
        let count = items(&entries).count();
        Self {
            title: title.into(),
            entries,
            highlight: Highlight::first_of(count),
            focus: cx.focus_handle(),
            mode,
            trigger: std::rc::Rc::default(),
        }
    }

    /// Makes the menu and gives it the keyboard.
    pub fn open(
        title: impl Into<SharedString>,
        entries: impl Into<std::rc::Rc<[Entry]>>,
        mode: Option<crate::theme::Mode>,
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) -> gpui::Entity<Self> {
        let menu = cx.new(|cx| Self::new(title, entries, mode, cx));
        let focus = menu.read(cx).focus.clone();
        window.focus(&focus, cx);
        menu
    }

    /// The highlighted item, by its place among the items.
    pub fn highlighted(&self) -> Option<usize> {
        self.highlight.current()
    }

    fn move_to(&mut self, highlight: Highlight, cx: &mut gpui::Context<Self>) {
        if highlight != self.highlight {
            self.highlight = highlight;
            cx.notify();
        }
    }

    fn choose(&mut self, index: usize, cx: &mut gpui::Context<Self>) {
        cx.emit(MenuEvent::Chose(index));
    }

    fn dismiss(&mut self, cx: &mut gpui::Context<Self>) {
        cx.emit(MenuEvent::Dismissed);
    }

    /// An item's key chooses it.
    fn key_down(&mut self, event: &gpui::KeyDownEvent, cx: &mut gpui::Context<Self>) {
        let m = &event.keystroke.modifiers;
        if m.control || m.alt || m.platform || m.function {
            return;
        }
        if let Some(index) = item_for_key(&self.entries, &event.keystroke.key) {
            cx.stop_propagation();
            self.choose(index, cx);
        }
    }

    /// The rows, `compact` (h 44, 14 px, rules inset 12) or not (h 32, 13 px, rules inset 8).
    fn rows(&self, compact: bool, t: &Waffle, cx: &mut gpui::Context<Self>) -> Vec<AnyElement> {
        let mut index = 0;
        let mut rows = Vec::with_capacity(self.entries.len());
        for entry in self.entries.iter() {
            match entry {
                Entry::Separator => rows.push(
                    div().flex_none().h(px(1.0)).my(px(4.0)).mx(px(if compact { 12.0 } else { 8.0 })).bg(t.rule).into_any_element(),
                ),
                Entry::Item(item) => {
                    let i = index;
                    index += 1;
                    let color = if item.danger { t.alert } else { t.ink };
                    let keys = crate::keycap::Caps::on(t).tone(if item.danger { crate::theme::KeyTone::Alert } else { crate::theme::KeyTone::Plain });
                    let row = div()
                        .id(("menu-item", i))
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_between()
                        .h(px(if compact { 44.0 } else { 32.0 }))
                        .px(px(12.0))
                        .rounded(px(4.0))
                        .text_size(px(if compact { 14.0 } else { 13.0 }))
                        .text_color(color)
                        .cursor_pointer()
                        .when(self.highlight.current() == Some(i), |row| row.bg(t.hover))
                        .on_mouse_move(cx.listener(move |menu, _, _, cx| menu.move_to(menu.highlight.with(i), cx)))
                        .on_click(cx.listener(move |menu, _, _, cx| menu.choose(i, cx)))
                        .child(item.label.clone())
                        .children(item.key.as_deref().map(|key| crate::text::key_hint(key, keys)));
                    rows.push(row.into_any_element());
                }
            }
        }
        rows
    }

    fn popover(&self, t: &Waffle, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let enter = crate::motion::Enter::Menu { from_above: true };
        div()
            .id("action-menu")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .w(px(POPOVER_WIDTH))
            .flex()
            .flex_col()
            .p(px(4.0))
            .bg(t.paper)
            .border_w(1.0)
            .border_color(t.rule)
            .rounded(px(8.0))
            .shadow(crate::dialog::shadow(8.0, 24.0, 0.12))
            .occlude()
            .on_mouse_down_out(cx.listener(|menu, _, _, cx| menu.dismiss(cx)))
            .children(self.rows(false, t, cx))
            .with_animation("action-menu-enter", enter.animation(), move |menu, p| {
                menu.opacity(enter.opacity(p)).relative().top(px(enter.offset(p, 0.0)))
            })
    }

    fn sheet(&self, size: gpui::Size<gpui::Pixels>, t: &Waffle, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let title = div().flex_none().pt(px(4.0)).px(px(12.0)).pb(px(8.0)).text_size(px(12.0)).line_height(px(18.0)).text_color(t.muted).child(self.title.clone());
        let cancel = crate::dialog::action("menu-cancel", "Cancel", crate::button::Look::Default, true, t)
            .h(px(44.0))
            .mt(px(8.0))
            .mx(px(4.0))
            .w_auto()
            .on_click(cx.listener(|menu, _, _, cx| menu.dismiss(cx)));
        let children = std::iter::once(title.into_any_element())
            .chain(self.rows(true, t, cx))
            .chain(std::iter::once(cancel.into_any_element()));
        let dismiss = cx.entity().downgrade();
        let on_scrim: crate::dialog::OnScrim = Box::new(move |_, cx| {
            let _ = dismiss.update(cx, |menu, cx| menu.dismiss(cx));
        });
        let window = div()
            .id("action-menu")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .relative()
            .w(px(f32::from(size.width)))
            .h(px(f32::from(size.height)))
            .child(crate::sheet::sheet_layer("action-sheet", children, Some(on_scrim), t));
        deferred(anchored().position(gpui::point(px(0.0), px(0.0))).child(window)).with_priority(10)
    }
}

impl gpui::Render for ActionMenu {
    fn render(&mut self, window: &mut gpui::Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let t = Waffle::for_window(self.mode, window);
        let size = crate::zoom::viewport(window);
        let compact = crate::fluid::Class::of(f32::from(size.width)) == crate::fluid::Class::Compact;
        let root = div()
            .absolute()
            .inset_0()
            .on_action(cx.listener(|menu, _: &Next, _, cx| menu.move_to(menu.highlight.next(), cx)))
            .on_action(cx.listener(|menu, _: &Previous, _, cx| menu.move_to(menu.highlight.previous(), cx)))
            .on_action(cx.listener(|menu, _: &First, _, cx| menu.move_to(menu.highlight.first(), cx)))
            .on_action(cx.listener(|menu, _: &Last, _, cx| menu.move_to(menu.highlight.last(), cx)))
            .on_action(cx.listener(|menu, _: &Choose, _, cx| {
                if let Some(i) = menu.highlight.current() {
                    menu.choose(i, cx);
                }
            }))
            .on_action(cx.listener(|menu, _: &Dismiss, _, cx| menu.dismiss(cx)))
            .on_key_down(cx.listener(|menu, event, _, cx| menu.key_down(event, cx)));
        if compact {
            return root.child(self.sheet(size, &t, cx)).into_any_element();
        }
        // Remember where the trigger is, and place the popover against it from the next frame.
        let trigger = self.trigger.clone();
        let record = gpui::canvas(
            move |bounds, window, _| {
                if trigger.get() != Some(bounds) {
                    trigger.set(Some(bounds));
                    window.refresh();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        let popover = self.trigger.get().map(|bounds| {
            deferred(
                anchored()
                    .attach(bounds, gpui::Anchor::BottomRight)
                    .anchor(gpui::Anchor::TopRight)
                    .offset(gpui::point(px(0.0), px(POPOVER_GAP)))
                    .child(self.popover(&t, cx)),
            )
            .with_priority(1)
        });
        root.child(record).children(popover).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_on_the_open_menus_own_trigger_closes_it_and_others_open_theirs() {
        let mut press = OutsidePress::default();
        press.began();
        assert!(press.opens(1, false), "a closed menu opens");
        press.began();
        press.closed(1);
        assert!(!press.opens(1, false), "its own ⋯ closed it: it stays closed, not reopened");
        press.began();
        press.closed(1);
        assert!(press.opens(2, false), "another row's ⋯ opens its menu");
        press.began();
        press.closed(1);
        press.began();
        assert!(press.opens(1, false), "a press elsewhere closed it, so the next ⋯ opens it");
        assert!(!press.opens(1, true), "an open menu's ⋯ closes it");
    }

    fn sample() -> Vec<Entry> {
        vec![
            Item::new("Refresh").key("R").into(),
            Item::new("Copy command").key("C").into(),
            Entry::Separator,
            Item::new("Settings").key(",").into(),
            Entry::Separator,
            Item::new("Hide provider").key("H").danger().into(),
        ]
    }

    #[test]
    fn keys_find_their_item_among_the_items() {
        let entries = sample();
        assert_eq!(item_for_key(&entries, "r"), Some(0));
        assert_eq!(item_for_key(&entries, ","), Some(2));
        assert_eq!(item_for_key(&entries, "H"), Some(3));
        assert_eq!(item_for_key(&entries, "x"), None);
        assert_eq!(items(&entries).count(), 4);
    }

    #[test]
    fn the_highlight_wraps_and_jumps() {
        let h = Highlight::first_of(4);
        assert_eq!(h.current(), Some(0));
        assert_eq!(h.previous().current(), Some(3));
        assert_eq!(h.next().next().current(), Some(2));
        assert_eq!(h.last().next().current(), Some(0));
        assert_eq!(h.last().first().current(), Some(0));
        assert_eq!(h.with(9), h);
    }

    #[test]
    fn an_empty_menu_highlights_nothing() {
        let h = Highlight::first_of(0);
        assert_eq!(h.current(), None);
        assert_eq!(h.next().current(), None);
        assert_eq!(h.previous().current(), None);
        assert_eq!(h.last().current(), None);
    }
}
