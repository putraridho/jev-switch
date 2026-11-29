//! The `/` menu above the input box, as a sheet: the title set into a bright rule with the
//! position on the right, the typed word as its `›` filter, the rows (grouped by purpose when
//! the list keeps the table's order), the selected command's arguments and description under
//! a dashed rule, and the keys.

use super::theme::Theme;
use crate::input::menu::{Item, Menu, MENU_ROWS};
use crate::render::look::Look;
use crate::render::sheet::{grouped_rows, sheet, Sheet, SheetRow};
use crate::render::wrap::wrap_to_width;

/// The most rows the selected item's description takes under the dashed rule.
const DETAIL_ROWS: usize = 2;

const KEYS: [(&str, &str); 4] = [("↑↓", "move"), ("tab", "complete"), ("⏎", "run"), ("esc", "close")];

/// A row: what a command does on the left and its name flush right; a bare choice or a file
/// is its name alone.
fn sheet_row(item: &Item, selected: bool) -> (Option<&'static str>, SheetRow) {
    let (text, right) = if item.detail.is_empty() { (item.label.clone(), String::new()) } else { (item.detail.clone(), item.label.clone()) };
    (item.group, SheetRow::new(text, "", selected).right(right))
}

/// About the selected item: its name with the arguments it takes, then what it does.
fn detail(item: &Item, w: usize, lk: &Look) -> Vec<String> {
    if item.usage.is_empty() && item.detail.is_empty() {
        return Vec::new();
    }
    let mut rows = vec![if item.usage.is_empty() { lk.ink(&item.label) } else { format!("{} {}", lk.ink(&item.label), lk.faint(&item.usage)) }];
    rows.extend(wrap_to_width(&item.detail, w).iter().filter(|l| !l.is_empty()).take(DETAIL_ROWS).map(|l| lk.secondary(l)));
    rows
}

pub(super) fn menu_rows(m: &Menu, w: usize, th: &Theme) -> Vec<String> {
    let lk = Look::new(th.0);
    let first = m.first_shown();
    let position = if m.items.len() > MENU_ROWS { format!("{}/{}", m.selected + 1, m.items.len()) } else { String::new() };
    let rows = m.items.iter().enumerate().skip(first).take(MENU_ROWS).map(|(i, item)| sheet_row(item, i == m.selected)).collect();
    let s = Sheet {
        title: &m.title,
        right: position,
        // The input line under the menu already shows what was typed: no second filter row.
        groups: grouped_rows(rows),
        detail: m.current().map(|i| detail(i, w, &lk)).unwrap_or_default(),
        keys: KEYS.to_vec(),
        ..Sheet::default()
    };
    sheet(&s, w, &lk)
}
