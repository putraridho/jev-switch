//! Tables in replies, per the table spec ("Reply table · v2"): columns keep the Markdown
//! alignment (`:--` left, `:-:` centre, `--:` right), cells keep inline code and bold, the
//! header row sits on the chip in 600 at 13 px, body cells a step under the reply's body (14
//! beside 16) with the first column in 500, numbers tabular, all on the page's 1.5 line. A table that
//! fits its column fills it (the first column 1.6 shares, the others 1, none narrower than its
//! content); a wider one keeps each column at its content's width and scrolls sideways inside
//! its box under a 40 px fade at the right edge. Below 520 it stacks to cards: the first cell
//! as the card's title (14/600), then each other column's header (muted) and value.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    canvas, div, linear_color_stop, linear_gradient, prelude::*, relative, AnyElement, Div, ElementId, FontWeight, Hsla,
    Window,
};
use waffle::select::{Scope, SelKey, Selectable};
use waffle::zoom::Borders;
use waffle::px;
use waffle::Waffle;

use super::rich::{highlight, Paragraph, RichSizes};
use crate::domain::rich::{Align, Table};

/// The header row's text size; body cells are a step under the reply's body (14 beside 16,
/// 13 beside 15), as the reply frames draw them.
pub const HEAD: f32 = 13.0;
/// How much smaller than the body text a body cell is.
pub const CELL_STEP: f32 = 2.0;
/// A compact card's title size.
pub const CARD_TITLE: f32 = 14.0;
/// A cell's padding: 8 above and below, 12 at the sides.
pub const PAD: (f32, f32) = (8.0, 12.0);
/// The first column's share of spare width against the others' 1.
pub const FIRST_SHARE: f32 = 1.6;
/// The widest a column grows for its content before its text wraps.
pub const MAX_COLUMN: f32 = 360.0;
/// The fade over the right edge of a table that scrolls.
pub const FADE: f32 = 40.0;
/// The line height of the design's cells, which set none and inherit the page's 1.5.
const NORMAL_LINE: f32 = 1.5;

/// Each column's width for content `natural` px wide (padding included) in `available` px:
/// a table that fits fills the space, sharing what is spare by [`FIRST_SHARE`] : 1 : 1…
/// without making a column narrower than its content; one that doesn't fit keeps the
/// natural widths. Returns the widths and whether the table is wider than `available`.
pub fn column_widths(natural: &[f32], available: f32) -> (Vec<f32>, bool) {
    let total: f32 = natural.iter().sum();
    if total > available || natural.is_empty() {
        return (natural.to_vec(), total > available);
    }
    let share = |column: usize| if column == 0 { FIRST_SHARE } else { 1.0 };
    // Water-filling: a column whose share is less than its content keeps its content's width,
    // and the rest share what is left, until no share is too small.
    let mut fixed = vec![false; natural.len()];
    loop {
        let free = available - natural.iter().zip(&fixed).filter(|(_, f)| **f).map(|(w, _)| w).sum::<f32>();
        let shares: f32 = (0..natural.len()).filter(|&c| !fixed[c]).map(share).sum();
        let mut changed = false;
        for column in 0..natural.len() {
            if !fixed[column] && natural[column] > free * share(column) / shares {
                fixed[column] = true;
                changed = true;
            }
        }
        if !changed {
            let widths = (0..natural.len())
                .map(|c| if fixed[c] { natural[c] } else { free * share(c) / shares })
                .collect();
            return (widths, false);
        }
    }
}

/// A table ready to draw.
#[derive(Debug)]
pub struct TableModel {
    align: Rc<[Align]>,
    head: Rc<[Paragraph]>,
    rows: Rc<[Rc<[Paragraph]>]>,
    /// The columns' content widths and the body cell size they were measured at.
    natural: RefCell<Option<(f32, Rc<[f32]>)>>,
}

impl TableModel {
    /// `table` of `source`, ready to draw.
    pub fn new(table: &Table, source: &str) -> Self {
        let cells = |row: &[crate::domain::rich::Text]| -> Rc<[Paragraph]> { row.iter().map(|c| Paragraph::new(c, source)).collect() };
        Self {
            align: table.align.iter().copied().collect(),
            head: cells(&table.head),
            rows: table.rows.iter().map(|row| cells(row)).collect(),
            natural: RefCell::new(None),
        }
    }

    /// How many columns it has.
    pub fn columns(&self) -> usize {
        self.align.len()
    }

    /// Each column's content width with its padding, measured with the window's text system
    /// the first time and kept.
    fn natural(&self, cell: f32, window: &Window, t: &Waffle) -> Rc<[f32]> {
        if let Some((size, widths)) = self.natural.borrow().as_ref() {
            if *size == cell {
                return Rc::clone(widths);
            }
        }
        let measure = |p: &Paragraph, size: f32, weight: FontWeight| -> f32 {
            if p.text().is_empty() {
                return 0.0;
            }
            let runs = p.runs(t.ink, weight, true, t);
            let layout = window.text_system().layout_line(p.text().as_ref(), px(size), &runs, None);
            waffle::unzoomed(f32::from(layout.width))
        };
        let widths: Rc<[f32]> = (0..self.columns())
            .map(|column| {
                let head = self.head.get(column).map_or(0.0, |p| measure(p, HEAD, FontWeight::SEMIBOLD));
                let body =
                    self.rows.iter().filter_map(|row| row.get(column)).map(|p| measure(p, cell, cell_weight(column))).fold(0.0, f32::max);
                (head.max(body) + 2.0 * PAD.1).ceil().min(MAX_COLUMN)
            })
            .collect();
        *self.natural.borrow_mut() = Some((cell, Rc::clone(&widths)));
        widths
    }
}

/// The first column's cells are 500, the others 400.
fn cell_weight(column: usize) -> FontWeight {
    if column == 0 {
        FontWeight::MEDIUM
    } else {
        FontWeight::NORMAL
    }
}

/// A cell's box: its padding, text size and alignment.
fn cell(align: Align, size: f32) -> Div {
    let d = div().py(px(PAD.0)).px(px(PAD.1)).text_size(px(size)).line_height(relative(NORMAL_LINE));
    match align {
        Align::Center => d.text_center(),
        Align::Right => d.text_right(),
        Align::Left | Align::None => d,
    }
}

/// The table drawn: cards when compact, else the grid.
///
/// With `keys` (the reply's scope and the block's index), every cell can be selected with the
/// mouse; cells read in order, row by row.
pub fn table(id: ElementId, keys: Option<(Scope, usize)>, model: &TableModel, sizes: RichSizes, window: &Window, t: &Waffle) -> Div {
    if sizes.compact {
        cards(keys, model, t)
    } else {
        grid(id, keys, model, sizes.body - CELL_STEP, window, t)
    }
}

/// One cell's text, selectable when it has a `key`.
fn piece(p: &Paragraph, key: Option<SelKey>, color: Hsla, weight: FontWeight, tabular: bool, t: &Waffle) -> AnyElement {
    let styled = p.styled(color, weight, tabular, t);
    match key {
        Some(key) if !p.rtl() => Selectable::new(key, p.text().clone(), styled, highlight(t)).into_any_element(),
        _ => styled.into_any_element(),
    }
}

/// The key of the cell at `row` and `column` of the table block, when its text can be selected.
fn cell_key(keys: Option<(Scope, usize)>, row: usize, column: usize) -> Option<SelKey> {
    keys.map(|(scope, block)| scope.cell(block, row, column))
}

/// The grid: a 1 px rule box, r 6; the header on the chip; rows ruled above. Each column
/// grows by its share from nothing and stops at its content's width, CSS's `flex: 1.6` /
/// `flex: 1` with `min-width: auto`, so a table that fits fills its column (the
/// [`column_widths`] rule) and a wider one keeps its content's widths and scrolls under the
/// fade.
fn grid(id: ElementId, keys: Option<(Scope, usize)>, model: &TableModel, size: f32, window: &Window, t: &Waffle) -> Div {
    let natural = model.natural(size, window, t);
    let total: f32 = natural.iter().sum();
    let row = |at: usize, cells: &[Paragraph], head: bool| -> Div {
        div()
            .flex()
            .w_full()
            .when(head, |r| r.bg(t.chip))
            .when(!head, |r| r.border_t_w(1.0).border_color(t.rule))
            .children((0..model.columns()).map(|column| {
                let align = model.align.get(column).copied().unwrap_or_default();
                let weight = if head { FontWeight::SEMIBOLD } else { cell_weight(column) };
                let mut c = cell(align, if head { HEAD } else { size }).min_w(px(natural[column])).flex_basis(px(0.0));
                c.style().flex_grow = Some(if column == 0 { FIRST_SHARE } else { 1.0 });
                c.children(cells.get(column).map(|p| piece(p, cell_key(keys, at, column), t.ink, weight, !head, t)))
            }))
    };
    // The fade is decided where the box's width is known, as it paints: no frame drawn with
    // last frame's width, so a table that fits never shows it, even for a frame.
    let fade = linear_gradient(90.0, linear_color_stop(t.paper.opacity(0.0), 0.0), linear_color_stop(t.paper, 1.0));
    let edge = canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            if scrolls(total, waffle::unzoomed(f32::from(bounds.size.width))) {
                let fade_width = px(FADE).min(bounds.size.width);
                let at = gpui::Bounds::new(gpui::point(bounds.right() - fade_width, bounds.top()), gpui::size(fade_width, bounds.size.height));
                window.paint_quad(gpui::fill(at, fade));
            }
        },
    )
    .absolute()
    .size_full();
    div()
        .relative()
        .border_w(1.0)
        .border_color(t.rule)
        .rounded(px(6.0))
        .overflow_hidden()
        .bg(t.paper)
        .child(
            div().id(id).overflow_x_scroll().child(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .min_w(px(total))
                    .child(row(0, &model.head, true))
                    .children(model.rows.iter().enumerate().map(|(n, cells)| row(n + 1, cells, false))),
            ),
        )
        .child(edge)
}

/// Whether content `total` px wide scrolls in a box whose inside is `inside` px wide.
fn scrolls(total: f32, inside: f32) -> bool {
    total > inside + 0.5
}

/// The cards: one per row, a 1 px rule box r 6, padded 8 × 12, 2 between lines, 8 between
/// cards.
fn cards(keys: Option<(Scope, usize)>, model: &TableModel, t: &Waffle) -> Div {
    div().flex().flex_col().gap(px(8.0)).children(model.rows.iter().enumerate().map(|(n, cells)| {
        let at = n + 1;
        let title = cells.first().map(|p| piece(p, cell_key(keys, at, 0), t.ink, FontWeight::SEMIBOLD, false, t));
        div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .py(px(PAD.0))
            .px(px(PAD.1))
            .border_w(1.0)
            .border_color(t.rule)
            .rounded(px(6.0))
            .bg(t.paper)
            .child(div().text_size(px(CARD_TITLE)).line_height(relative(NORMAL_LINE)).children(title))
            .children((1..model.columns()).map(|column| {
                let label = model.head.get(column).map(|p| piece(p, cell_key(keys, 0, column), t.muted, FontWeight::NORMAL, false, t));
                let value = cells.get(column).map(|p| piece(p, cell_key(keys, at, column), t.ink, FontWeight::NORMAL, true, t));
                card_line(label, value)
            }))
    }))
}

fn card_line(label: Option<AnyElement>, value: Option<AnyElement>) -> Div {
    div()
        .flex()
        .justify_between()
        .gap(px(12.0))
        .text_size(px(HEAD))
        .line_height(relative(NORMAL_LINE))
        .child(div().children(label))
        .child(div().text_right().children(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_that_fits_fills_its_column_by_shares() {
        let (widths, scrolls) = column_widths(&[120.0, 80.0, 60.0, 80.0], 608.0);
        assert!(!scrolls);
        let unit = 608.0 / 4.6;
        for (got, want) in widths.iter().zip([1.6 * unit, unit, unit, unit]) {
            assert!((got - want).abs() < 0.01, "{widths:?}");
        }
    }

    #[test]
    fn a_wide_column_keeps_its_content_and_the_rest_share() {
        let (widths, scrolls) = column_widths(&[300.0, 80.0, 80.0], 500.0);
        assert!(!scrolls);
        assert_eq!(widths, [300.0, 100.0, 100.0]);
    }

    #[test]
    fn a_table_wider_than_its_column_keeps_natural_widths_and_scrolls() {
        let natural = [220.0, 110.0, 90.0, 110.0, 110.0, 90.0];
        let (widths, scrolls) = column_widths(&natural, 558.0);
        assert!(scrolls);
        assert_eq!(widths, natural);
    }

    #[test]
    fn the_fade_shows_only_when_the_content_is_wider_than_the_inside_of_the_box() {
        assert!(!scrolls(600.0, 600.0), "a table that just fits has no fade");
        assert!(!scrolls(601.4, 601.0), "half a pixel of rounding is not scrolling");
        assert!(scrolls(602.0, 600.0));
    }
}
