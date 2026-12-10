//! The warning and critical marks: their rule (between 50 and 100, critical above warning),
//! the dot rail they are dragged along, and the preview's words.

/// The lowest a mark may be.
pub const LOW: u8 = 50;
/// The highest.
pub const HIGH: u8 = 100;
/// The labels on the rail.
pub const TICKS: [u8; 6] = [50, 60, 70, 80, 90, 100];
/// The rail's padding at each end, so a marker at 50 or 100 stays inside it.
const END: f32 = 6.0;

/// A pair of marks that keeps the rule.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Marks {
    /// Where a meter turns red.
    pub warn: u8,
    /// Where it is critical.
    pub critical: u8,
}

/// Why a pair of marks was refused.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refused {
    /// A mark outside 50–100 (warning at most 99).
    OutOfRange,
    /// Critical at or below warning.
    NotAbove,
}

impl Marks {
    /// The marks of the settings' basis points.
    pub fn of(warn_bp: u16, critical_bp: u16) -> Self {
        let whole = |bp: u16| u8::try_from((bp + 50) / 100).unwrap_or(HIGH);
        Self { warn: whole(warn_bp), critical: whole(critical_bp) }
    }

    /// The marks `warn` and `critical`, when they keep the rule.
    pub fn checked(warn: u8, critical: u8) -> Result<Self, Refused> {
        if !(LOW..HIGH).contains(&warn) || !(LOW..=HIGH).contains(&critical) {
            Err(Refused::OutOfRange)
        } else if critical <= warn {
            Err(Refused::NotAbove)
        } else {
            Ok(Self { warn, critical })
        }
    }

    /// In basis points, for the settings.
    pub fn basis_points(self) -> (u16, u16) {
        (u16::from(self.warn) * 100, u16::from(self.critical) * 100)
    }

    /// The two markers sit close enough that their labels lean apart.
    pub fn close(self) -> bool {
        self.critical.abs_diff(self.warn) < 12
    }
}

/// The line under the number boxes: the rule, or why the value was refused.
pub fn help(refused: Option<Refused>, kept: Marks) -> String {
    match refused {
        None => "Between 50 and 100. Critical stays above warning.".to_owned(),
        Some(Refused::NotAbove) => format!(
            "Critical must be above warning ({}%). Not saved; it goes back to {}% when you leave the field.",
            kept.warn, kept.critical
        ),
        Some(Refused::OutOfRange) => format!(
            "Use a number between 50 and 100. Not saved; it goes back to {}% when you leave the field.",
            kept.critical
        ),
    }
}

/// How a rail dot is drawn.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Dot {
    /// Below the warning mark: a hollow 6 px ring.
    Below,
    /// From warning: an 8 px dot in the alert colour.
    Warn,
    /// From critical: a 10 px dot in the critical fill.
    Critical,
}

impl Dot {
    /// Its diameter.
    pub fn size(self) -> f32 {
        match self {
            Self::Below => 6.0,
            Self::Warn => 8.0,
            Self::Critical => 10.0,
        }
    }
}

/// The rail's dots, 50 % to 100 %: 26 at compact, 51 otherwise (one per percent).
pub fn rail(marks: Marks, compact: bool) -> Vec<(f32, Dot)> {
    let count = if compact { 26 } else { 51 };
    (0..count)
        .map(|i| {
            let pct = 50.0 + i as f32 * 50.0 / (count - 1) as f32;
            let dot = if pct >= f32::from(marks.critical) {
                Dot::Critical
            } else if pct >= f32::from(marks.warn) {
                Dot::Warn
            } else {
                Dot::Below
            };
            (pct, dot)
        })
        .collect()
}

/// Where `pct` sits along a rail `width` wide.
pub fn x(pct: f32, width: f32) -> f32 {
    (pct - 50.0) / 50.0 * (width - 2.0 * END) + END
}

/// The whole percent at `x` along a rail `width` wide, kept between 50 and 100.
pub fn pct_at(x: f32, width: f32) -> u8 {
    let pct = 50.0 + (x - END) / (width - 2.0 * END).max(1.0) * 50.0;
    // In range by the clamp, so the cast cannot truncate.
    pct.round().clamp(f32::from(LOW), f32::from(HIGH)) as u8
}

/// The preview's sentence for a meter at `value` percent.
pub fn preview(value: u8, warn: u8) -> String {
    if value >= warn {
        format!("Past the {warn}% mark, so it turns red.")
    } else {
        format!("Below {warn}%, so it stays ink.")
    }
}

/// A dot of the preview's 10 × 10 waffle.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Cell {
    /// Not used: an outline.
    Empty,
    /// Used, in ink.
    Used,
    /// Used past the warning mark while the meter is past it: red.
    Past,
}

/// The preview waffle's dots, top row first, filling from the bottom left.
pub fn cells(value: u8, warn: u8) -> [Cell; 100] {
    std::array::from_fn(|i| {
        let index = (9 - i / 10) * 10 + i % 10;
        match index {
            _ if index >= usize::from(value) => Cell::Empty,
            _ if value >= warn && index >= usize::from(warn) => Cell::Past,
            _ => Cell::Used,
        }
    })
}

/// The meter the preview shows: the fullest window any provider reports ("Claude 7-day"),
/// as its label and percent.
pub fn preview_meter(snapshot: &jev_usage_core::ipc::Snapshot) -> Option<(String, u8)> {
    use jev_usage_core::ipc::{MeterView, UsageView};
    snapshot
        .providers
        .iter()
        .filter(|p| p.enabled)
        .filter_map(|p| match &p.usage {
            UsageView::Known { reading } | UsageView::Stale { reading, .. } => Some((p.provider, reading)),
            _ => None,
        })
        .flat_map(|(key, reading)| {
            reading.meters.iter().filter_map(move |m| match m {
                MeterView::Window { window, used_bp, .. } => Some((
                    format!("{} {}", jev_usage_core::text::provider_name(key), jev_usage_core::text::window_name(window)),
                    u8::try_from(used_bp / 100).unwrap_or(HIGH),
                )),
                MeterView::Balance { .. } => None,
            })
        })
        .max_by_key(|(_, used)| *used)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_preview_fills_from_the_bottom_and_reddens_past_the_mark() {
        let c = cells(84, 80);
        assert_eq!(c[90], Cell::Used);
        assert_eq!((c[10], c[13], c[14], c[0]), (Cell::Past, Cell::Past, Cell::Empty, Cell::Empty));
        assert!(cells(70, 80).iter().all(|c| *c != Cell::Past));
    }

    #[test]
    fn critical_stays_above_warning_inside_the_range() {
        assert_eq!(Marks::checked(80, 95), Ok(Marks { warn: 80, critical: 95 }));
        assert_eq!(Marks::checked(80, 75), Err(Refused::NotAbove));
        assert_eq!(Marks::checked(80, 80), Err(Refused::NotAbove));
        assert_eq!(Marks::checked(40, 95), Err(Refused::OutOfRange));
        assert_eq!(Marks::checked(100, 100), Err(Refused::OutOfRange));
        assert_eq!(Marks::of(8_000, 9_500).basis_points(), (8_000, 9_500));
    }

    #[test]
    fn the_refusal_names_what_is_kept() {
        let kept = Marks { warn: 80, critical: 95 };
        assert_eq!(
            help(Some(Refused::NotAbove), kept),
            "Critical must be above warning (80%). Not saved; it goes back to 95% when you leave the field."
        );
    }

    #[test]
    fn the_rail_has_a_dot_per_percent_and_maps_back() {
        let dots = rail(Marks { warn: 80, critical: 95 }, false);
        assert_eq!(dots.len(), 51);
        assert_eq!(dots[29].1, Dot::Below);
        assert_eq!(dots[30].1, Dot::Warn);
        assert_eq!(dots[45].1, Dot::Critical);
        assert_eq!(rail(Marks { warn: 80, critical: 95 }, true).len(), 26);
        let width = 400.0;
        for pct in [50u8, 73, 100] {
            assert_eq!(pct_at(x(f32::from(pct), width), width), pct);
        }
        assert_eq!(pct_at(-20.0, width), 50);
    }

    #[test]
    fn the_preview_says_why_it_is_red() {
        assert_eq!(preview(84, 80), "Past the 80% mark, so it turns red.");
        assert_eq!(preview(84, 85), "Below 85%, so it stays ink.");
    }
}
