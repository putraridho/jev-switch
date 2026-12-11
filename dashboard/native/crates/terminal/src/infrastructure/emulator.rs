//! The terminal's screen: `vt100` reads the shell's output and this turns what it holds into
//! the domain's rows of runs. The snapshot is rebuilt only when the output changed.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::domain::screen::{Cell, Row, Run, Snapshot};
use crate::domain::tone::{fold, Ansi};

/// The scrollback kept per tab, in rows.
const SCROLLBACK: usize = 2000;

fn dimension(n: u16) -> std::num::NonZeroU16 {
    std::num::NonZeroU16::new(n.max(1)).unwrap_or(std::num::NonZeroU16::MIN)
}

fn ansi(color: vt100::Color) -> Ansi {
    match color {
        vt100::Color::Default => Ansi::Default,
        vt100::Color::Idx(n) => Ansi::Index(n),
        vt100::Color::Rgb(r, g, b) => Ansi::Rgb(r, g, b),
    }
}

/// The screen of one process, shared between the thread that reads its output and the view.
pub struct Emulator {
    parser: Mutex<vt100::Parser>,
    generation: AtomicU64,
    cached: Mutex<(u64, Arc<Snapshot>)>,
}

impl Emulator {
    /// A blank screen of `rows` by `cols`.
    pub fn new(rows: u16, cols: u16) -> Self {
        Self { parser: Mutex::new(vt100::Parser::new(dimension(rows), dimension(cols), SCROLLBACK)), generation: AtomicU64::new(1), cached: Mutex::new((0, Arc::new(Snapshot::default()))) }
    }

    fn parser(&self) -> MutexGuard<'_, vt100::Parser> {
        self.parser.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Reads `bytes` of output.
    pub fn feed(&self, bytes: &[u8]) {
        self.parser().process(bytes);
        self.generation.fetch_add(1, Ordering::Release);
    }

    /// The grid is now `rows` by `cols`.
    pub fn resize(&self, rows: u16, cols: u16) {
        self.parser().set_size(dimension(rows), dimension(cols));
        self.generation.fetch_add(1, Ordering::Release);
    }

    /// The screen now: the one built last while nothing changed since.
    pub fn snapshot(&self) -> Arc<Snapshot> {
        let generation = self.generation.load(Ordering::Acquire);
        let mut cached = self.cached.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if cached.0 != generation {
            *cached = (generation, Arc::new(build(self.parser().screen())));
        }
        Arc::clone(&cached.1)
    }

    /// Whether the program asked for application cursor keys.
    pub fn app_cursor(&self) -> bool {
        self.parser().screen().application_cursor()
    }

    /// Whether the program asked for bracketed pastes.
    pub fn bracketed_paste(&self) -> bool {
        self.parser().screen().bracketed_paste()
    }

    /// The text from `from` to `to`, reading order, the end cell included.
    pub fn text(&self, from: Cell, to: Cell) -> String {
        self.parser().screen().contents_between(from.row, from.col, to.row, to.col.saturating_add(1))
    }
}

/// The domain's rows from `screen`.
fn build(screen: &vt100::Screen) -> Snapshot {
    let (rows, cols) = (screen.size().0.get(), screen.size().1.get());
    let mut out = Vec::with_capacity(usize::from(rows));
    for r in 0..rows {
        let mut runs: Vec<Run> = Vec::new();
        // Blanks pile up here and are written only when text follows them: no trailing spaces.
        let mut pending = String::new();
        for c in 0..cols {
            let Some(cell) = screen.cell(r, c) else { continue };
            if cell.is_wide_continuation() {
                continue;
            }
            let text = if cell.has_contents() { cell.contents() } else { " " };
            let plain = !cell.has_contents() && !cell.inverse() && !cell.underline();
            if plain {
                pending.push(' ');
                continue;
            }
            let tone = fold(ansi(cell.fgcolor()), cell.dim());
            let (bold, underline, inverse) = (cell.bold(), cell.underline(), cell.inverse());
            let same = |run: &Run| run.tone == tone && run.bold == bold && run.underline == underline && run.inverse == inverse;
            if !pending.is_empty() {
                // The blanks before this cell belong to the run that ends before them, if
                // it has the same look, else to a quiet run of their own.
                match runs.last_mut() {
                    Some(last) if same(last) => last.text.push_str(&pending),
                    _ => runs.push(Run { text: std::mem::take(&mut pending), tone: crate::domain::tone::Tone::Ink, bold: false, underline: false, inverse: false }),
                }
                pending.clear();
            }
            match runs.last_mut() {
                Some(last) if same(last) => last.text.push_str(text),
                _ => runs.push(Run { text: text.to_owned(), tone, bold, underline, inverse }),
            }
        }
        out.push(Row { runs });
    }
    let cursor = (!screen.hide_cursor()).then(|| screen.cursor_position());
    Snapshot { rows: out, cursor, cols }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::tone::Tone;

    #[test]
    fn output_becomes_rows_of_runs_in_tones() {
        let screen = Emulator::new(4, 40);
        screen.feed(b"$ ls\r\n\x1b[32mok\x1b[0m done \x1b[31mfailed\x1b[0m\r\n");
        let snapshot = screen.snapshot();
        assert_eq!(snapshot.rows[0].text(), "$ ls");
        let second: Vec<(String, Tone)> = snapshot.rows[1].runs.iter().map(|run| (run.text.clone(), run.tone)).collect();
        assert_eq!(second, [("ok".to_owned(), Tone::Added), (" done ".to_owned(), Tone::Ink), ("failed".to_owned(), Tone::Alert)]);
        assert_eq!(snapshot.cursor, Some((2, 0)));
        assert_eq!(snapshot.used_rows(), 2);
    }

    #[test]
    fn the_snapshot_is_reused_until_the_output_changes() {
        let screen = Emulator::new(3, 20);
        screen.feed(b"a");
        let (one, two) = (screen.snapshot(), screen.snapshot());
        assert!(Arc::ptr_eq(&one, &two));
        screen.feed(b"b");
        assert!(!Arc::ptr_eq(&one, &screen.snapshot()));
    }

    #[test]
    fn modes_a_selection_and_a_resize_are_read() {
        let screen = Emulator::new(3, 20);
        screen.feed(b"hello world\x1b[?1h\x1b[?2004h");
        assert!(screen.app_cursor() && screen.bracketed_paste());
        assert_eq!(screen.text(Cell { row: 0, col: 6 }, Cell { row: 0, col: 10 }), "world");
        screen.resize(5, 30);
        assert_eq!(screen.snapshot().rows.len(), 5);
        assert_eq!(screen.snapshot().cols, 30);
    }
}
