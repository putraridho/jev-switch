//! The waffle meter: 100 dots in a 10 × 10 grid, one per percent, filled row by row from the
//! top. Past the warn level the filled dots of a raised meter turn the critical colour; a
//! triangle at the right marks the warn row (and the critical row once a meter reaches it).

/// Dots per row and rows per meter.
pub const SIDE: usize = 10;

/// One dot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Cell {
    /// Used, below the warn level (ink).
    Used,
    /// Used, past the warn level on a raised meter (critical colour).
    Over,
    /// Not used (a faint ring).
    Free,
    /// No current number: a stale meter's free dots, or every dot while pending (a rule ring).
    Quiet,
}

/// A triangle beside a row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Marker {
    /// The warn level (muted).
    Warn(usize),
    /// The critical level, once reached (alert).
    Critical(usize),
}

/// What a meter is drawn from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Waffle {
    /// Whole percent used, 0 to 100.
    pub used: u8,
    /// At or past the warn level, and current.
    pub raised: bool,
    /// The number is the last good one, not a current one.
    pub stale: bool,
    /// No number yet.
    pub pending: bool,
    /// The warn level, whole percent.
    pub warn_at: u8,
    /// The critical level, whole percent.
    pub critical_at: u8,
}

impl Waffle {
    /// A meter with no number yet.
    pub fn pending(warn_at: u8, critical_at: u8) -> Self {
        Self { used: 0, raised: false, stale: false, pending: true, warn_at, critical_at }
    }

    /// The 100 dots, row by row from the top left.
    pub fn cells(&self) -> Vec<Cell> {
        let used = if self.pending { 0 } else { usize::from(self.used.min(100)) };
        let warn = usize::from(self.warn_at);
        (0..SIDE * SIDE)
            .map(|index| match (index < used, self.stale, self.pending) {
                (true, false, _) if self.raised && index >= warn => Cell::Over,
                (true, false, _) => Cell::Used,
                (true, true, _) => Cell::Free,
                (false, _, true) | (false, true, _) => Cell::Quiet,
                (false, false, false) => Cell::Free,
            })
            .collect()
    }

    /// The triangles to draw (none while pending).
    pub fn markers(&self) -> Vec<Marker> {
        if self.pending {
            return Vec::new();
        }
        let critical =
            (!self.stale && self.used >= self.critical_at).then(|| row_of(self.critical_at));
        let warn = row_of(self.warn_at);
        let mut markers = Vec::new();
        if critical != Some(warn) {
            markers.push(Marker::Warn(warn));
        }
        if let Some(row) = critical {
            markers.push(Marker::Critical(row));
        }
        markers
    }
}

/// The row a level's last dot sits in: 80% is the end of row 8 (index 7).
fn row_of(percent: u8) -> usize {
    (usize::from(percent.clamp(1, 100)) - 1) / SIDE
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meter(used: u8, raised: bool) -> Waffle {
        Waffle { used, raised, stale: false, pending: false, warn_at: 80, critical_at: 95 }
    }

    #[test]
    fn dots_fill_from_the_top_and_turn_past_the_warn_level() {
        let cells = meter(84, true).cells();
        assert_eq!(cells.iter().filter(|c| **c == Cell::Used).count(), 80);
        assert_eq!(cells.iter().filter(|c| **c == Cell::Over).count(), 4);
        assert_eq!(cells[80], Cell::Over);
        assert_eq!(cells[84], Cell::Free);
        assert_eq!(meter(62, false).cells().iter().filter(|c| **c == Cell::Used).count(), 62);
    }

    #[test]
    fn the_warn_triangle_marks_row_eight_and_critical_joins_once_reached() {
        assert_eq!(meter(62, false).markers(), [Marker::Warn(7)]);
        assert_eq!(meter(97, true).markers(), [Marker::Warn(7), Marker::Critical(9)]);
        let same_row = Waffle { critical_at: 80, ..meter(90, true) };
        assert_eq!(same_row.markers(), [Marker::Critical(7)]);
    }

    #[test]
    fn a_stale_meter_keeps_its_number_quietly_and_pending_shows_none() {
        let stale = Waffle { stale: true, ..meter(62, true) };
        let cells = stale.cells();
        assert!(cells[..62].iter().all(|c| *c == Cell::Free));
        assert!(cells[62..].iter().all(|c| *c == Cell::Quiet));
        let pending = Waffle::pending(80, 95);
        assert!(pending.cells().iter().all(|c| *c == Cell::Quiet));
        assert!(pending.markers().is_empty());
    }
}
