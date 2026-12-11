//! The screen as the panel draws it: rows of runs, each in one tone, and where the cursor is.

use super::tone::Tone;

/// Text that is drawn alike.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Run {
    /// The characters.
    pub text: String,
    /// Their tone.
    pub tone: Tone,
    /// Bold.
    pub bold: bool,
    /// Underlined.
    pub underline: bool,
    /// Foreground and background swapped (the cursor's block, a selection some programs draw).
    pub inverse: bool,
}

/// One row of the screen, without its trailing blanks.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Row {
    /// The runs, left to right.
    pub runs: Vec<Run>,
}

impl Row {
    /// The row as plain text.
    pub fn text(&self) -> String {
        self.runs.iter().map(|run| run.text.as_str()).collect()
    }
}

/// What the terminal shows now.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Snapshot {
    /// Every row of the grid, the empty ones included.
    pub rows: Vec<Row>,
    /// The cursor's row and column, when it is shown.
    pub cursor: Option<(u16, u16)>,
    /// How many columns the grid has.
    pub cols: u16,
}

impl Snapshot {
    /// The last row that has anything in it, so the dock can follow the output.
    pub fn used_rows(&self) -> usize {
        self.rows.iter().rposition(|row| !row.runs.is_empty()).map_or(0, |at| at + 1)
    }
}

/// A cell of the grid.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Cell {
    /// The row.
    pub row: u16,
    /// The column.
    pub col: u16,
}

/// What the pointer selected: from where it went down to where it is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Selection {
    /// Where it started.
    pub from: Cell,
    /// Where it is now.
    pub to: Cell,
}

impl Selection {
    /// The first cell and the last, in reading order.
    pub fn ordered(&self) -> (Cell, Cell) {
        if self.from <= self.to {
            (self.from, self.to)
        } else {
            (self.to, self.from)
        }
    }

    /// A press without a drag selects nothing.
    pub fn is_empty(&self) -> bool {
        self.from == self.to
    }

    /// Whether row `row` has any of it selected.
    pub fn touches(&self, row: u16) -> bool {
        let (first, last) = self.ordered();
        !self.is_empty() && row >= first.row && row <= last.row
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_selection_reads_in_order_whichever_way_it_was_dragged() {
        let up = Selection { from: Cell { row: 4, col: 3 }, to: Cell { row: 2, col: 9 } };
        assert_eq!(up.ordered(), (Cell { row: 2, col: 9 }, Cell { row: 4, col: 3 }));
        assert!(up.touches(3) && !up.touches(5));
        let press = Selection { from: Cell { row: 1, col: 1 }, to: Cell { row: 1, col: 1 } };
        assert!(press.is_empty() && !press.touches(1));
    }

    #[test]
    fn the_used_rows_stop_at_the_last_with_text() {
        let run = |text: &str| Row { runs: vec![Run { text: text.into(), tone: Tone::Ink, bold: false, underline: false, inverse: false }] };
        let snapshot = Snapshot { rows: vec![run("a"), Row::default(), run("b"), Row::default()], cursor: None, cols: 80 };
        assert_eq!(snapshot.used_rows(), 3);
        assert_eq!(Snapshot::default().used_rows(), 0);
    }
}
