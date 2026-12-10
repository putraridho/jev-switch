//! The conversation, kept by the app in the full-screen layout (inline, the terminal's own
//! scrollback keeps it). Lines are already styled and laid out for the chat pane; the pane
//! shows the newest ones, or an older stretch while the person scrolls back.

/// The most lines kept; the oldest go first.
const MAX_LINES: usize = 20_000;

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Debug, Default)]
pub struct Transcript {
    lines: Vec<String>,
    /// How many lines the view is above the newest (0 follows the end).
    scroll: usize,
    /// Lines dropped off the top so far, so a line's number stays the same.
    dropped: usize,
    /// The latest pieces that arrived while the screen moves: the number of their first line
    /// and when, oldest first. Only the last few are kept; older ones have long inked in.
    arrivals: VecDeque<(usize, Option<Instant>)>,
    /// The rows [`Transcript::window_cut`] gave last, kept for the next frame.
    cuts: Mutex<Cuts>,
}

/// The lines of the last window, each cut to `width` columns. A line never changes once it
/// arrived and lines are numbered across drops and clears, so a line's cut at one width is
/// the same on every frame: only the lines that scrolled into the window are cut again.
#[derive(Debug, Default)]
struct Cuts {
    width: usize,
    /// The number (counting dropped lines) of the line `rows[0]` is.
    first: usize,
    rows: Vec<String>,
}

/// How many recent arrivals are remembered for their ink-in.
const ARRIVALS: usize = 16;

impl Transcript {
    /// Add finished output, each row closing its own colour. While scrolled back the view
    /// stays on what is being read.
    pub fn push_text(&mut self, text: &str) {
        self.push_text_at(text, None);
    }

    /// [`Transcript::push_text`], noting that the text arrived at `at` (when it is to ink in).
    /// Returns how many lines it added.
    pub fn push_text_at(&mut self, text: &str, at: Option<Instant>) -> usize {
        let before = self.lines.len();
        self.arrivals.push_back((self.dropped + before, at));
        if self.arrivals.len() > ARRIVALS {
            self.arrivals.pop_front();
        }
        self.lines.extend(crate::render::ansi::split_styled_lines(text));
        let added = self.lines.len() - before;
        if self.scroll > 0 {
            self.scroll += added;
        }
        if self.lines.len() > MAX_LINES {
            let drop = self.lines.len() - MAX_LINES;
            self.lines.drain(..drop);
            self.dropped += drop;
            self.scroll = self.scroll.saturating_sub(drop);
        }
        added
    }

    pub fn clear(&mut self) {
        self.arrivals.clear();
        self.dropped += self.lines.len();
        self.lines.clear();
        self.scroll = 0;
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Lines the view is above the end.
    pub fn scrolled(&self) -> usize {
        self.scroll
    }

    /// Move the view `by` lines (positive goes back in time) in a pane `height` rows tall.
    pub fn scroll_by(&mut self, by: isize, height: usize) {
        let max = self.lines.len().saturating_sub(height);
        let next = if by >= 0 { self.scroll.saturating_add(by as usize) } else { self.scroll.saturating_sub(by.unsigned_abs()) };
        self.scroll = next.min(max);
    }

    pub fn to_end(&mut self) {
        self.scroll = 0;
    }

    pub fn to_start(&mut self, height: usize) {
        self.scroll = self.lines.len().saturating_sub(height);
    }

    /// Exactly `height` rows: the newest lines (or the stretch scrolled to), the rest blank
    /// above when the conversation is shorter than the pane.
    pub fn window(&self, height: usize) -> Vec<String> {
        let (start, end) = self.span(height);
        let mut rows: Vec<String> = Vec::with_capacity(height);
        rows.resize(height.saturating_sub(end - start), String::new());
        rows.extend(self.lines[start..end].iter().cloned());
        rows
    }

    /// [`Transcript::window`] with each row cut to `width` columns, as
    /// [`crate::render::truncate_to_width`] cuts it, cutting only the rows not cut last time.
    pub fn window_cut(&self, height: usize, width: usize) -> Vec<String> {
        let (start, end) = self.span(height);
        let first = self.dropped + start;
        let mut cuts = self.cuts.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut kept = if cuts.width == width { std::mem::take(&mut cuts.rows) } else { Vec::new() };
        let kept_first = cuts.first;
        let fresh: Vec<String> = (start..end)
            .map(|i| match (self.dropped + i).checked_sub(kept_first).and_then(|k| kept.get_mut(k)) {
                Some(row) => std::mem::take(row),
                None => crate::render::truncate_to_width(&self.lines[i], width),
            })
            .collect();
        let mut rows: Vec<String> = Vec::with_capacity(height);
        rows.resize(height.saturating_sub(end - start), String::new());
        rows.extend(fresh.iter().cloned());
        *cuts = Cuts { width, first, rows: fresh };
        rows
    }

    /// The lines [`Transcript::window`] shows, as `start..end`.
    fn span(&self, height: usize) -> (usize, usize) {
        let end = self.lines.len().saturating_sub(self.scroll.min(self.lines.len().saturating_sub(height)));
        (end.saturating_sub(height), end)
    }

    /// For each row [`Transcript::window`] gives, how long it has been inking in at `now`: its
    /// piece arrived, then each row starts a short stagger after the one above it (a row whose
    /// turn has not come is at zero, still empty). `None` for a blank row, a row that arrived
    /// with no ink-in, or one that has long finished.
    pub fn ages(&self, height: usize, now: Instant) -> Vec<Option<Duration>> {
        let (start, end) = self.span(height);
        let mut ages = vec![None; height.saturating_sub(end - start)];
        ages.extend((start..end).map(|i| {
            let n = self.dropped + i;
            let &(first, at) = self.arrivals.iter().rev().find(|(first, _)| *first <= n)?;
            let since = now.saturating_duration_since(at?);
            if since >= crate::render::motion::BLOCK_TIME {
                return None;
            }
            Some(since.saturating_sub(crate::render::motion::Motion::stagger(n - first)))
        }));
        ages
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(n: usize) -> Transcript {
        let mut t = Transcript::default();
        t.push_text(&(1..=n).map(|i| format!("l{i}")).collect::<Vec<_>>().join("\n"));
        t
    }

    #[test]
    fn a_short_conversation_sits_at_the_bottom_of_the_pane() {
        assert_eq!(lines(2).window(4), vec!["", "", "l1", "l2"]);
    }

    #[test]
    fn the_pane_follows_the_end_and_scrolls_back_and_clamps() {
        let mut t = lines(10);
        assert_eq!(t.window(3), vec!["l8", "l9", "l10"]);
        t.scroll_by(4, 3);
        assert_eq!(t.window(3), vec!["l4", "l5", "l6"]);
        t.scroll_by(100, 3);
        assert_eq!(t.window(3), vec!["l1", "l2", "l3"], "stops at the first line");
        t.scroll_by(-100, 3);
        assert_eq!(t.window(3), vec!["l8", "l9", "l10"]);
    }

    #[test]
    fn new_output_does_not_move_a_view_scrolled_back() {
        let mut t = lines(10);
        t.scroll_by(2, 3);
        assert_eq!(t.window(3), vec!["l6", "l7", "l8"]);
        t.push_text("a\nb");
        assert_eq!(t.window(3), vec!["l6", "l7", "l8"]);
        t.to_end();
        assert_eq!(t.window(3), vec!["l10", "a", "b"]);
    }

    #[test]
    fn a_painted_block_keeps_its_colour_on_every_row_and_leaks_none() {
        let mut t = Transcript::default();
        t.push_text("\x1b[31mfailed one\nfailed two\x1b[0m");
        assert_eq!(t.window(2), ["\x1b[31mfailed one\x1b[0m", "\x1b[31mfailed two\x1b[0m"]);
    }

    #[test]
    fn only_rows_that_just_arrived_ink_in_each_a_little_after_the_one_above() {
        use crate::render::motion::{Motion, BLOCK_TIME};
        let mut t = lines(2);
        let t0 = Instant::now();
        assert_eq!(t.push_text_at("a\nb", Some(t0)), 2);
        t.push_text_at("quiet", None);
        let ms = Duration::from_millis;
        assert_eq!(t.ages(6, t0 + ms(50)), [None, None, None, Some(ms(50)), Some(ms(50) - Motion::stagger(1)), None]);
        assert!(t.ages(6, t0 + BLOCK_TIME).iter().all(Option::is_none), "and then never again");
        t.clear();
        assert!(t.ages(3, t0).iter().all(Option::is_none));
    }

    #[test]
    fn a_cut_window_is_the_window_cut_whatever_happened_since_the_last_one() {
        use crate::render::truncate_to_width;
        let mut t = Transcript::default();
        let check = |t: &Transcript, height: usize, width: usize| {
            let cut: Vec<String> = t.window(height).iter().map(|l| truncate_to_width(l, width)).collect();
            assert_eq!(t.window_cut(height, width), cut, "{height} rows at {width}");
        };
        check(&t, 3, 10);
        t.push_text(&(0..30).map(|i| format!("\x1b[31mline {i} {}\x1b[0m", "word ".repeat(i % 7))).collect::<Vec<_>>().join("\n"));
        for (height, width) in [(5, 12), (5, 12), (8, 12), (4, 12), (4, 30), (6, 9), (40, 9)] {
            check(&t, height, width);
        }
        t.scroll_by(3, 5);
        check(&t, 5, 9);
        t.scroll_by(-1, 5);
        check(&t, 5, 9);
        t.push_text("new\nrows");
        check(&t, 5, 9);
        t.to_end();
        check(&t, 5, 9);
        t.push_text(&"x y z\n".repeat(MAX_LINES));
        check(&t, 5, 9);
        t.clear();
        check(&t, 5, 9);
        t.push_text("after the clear");
        check(&t, 5, 9);
    }

    #[test]
    fn the_oldest_lines_go_first_when_it_gets_long() {
        let mut t = Transcript::default();
        t.push_text(&"x\n".repeat(MAX_LINES + 50));
        assert_eq!(t.len(), MAX_LINES);
    }
}
