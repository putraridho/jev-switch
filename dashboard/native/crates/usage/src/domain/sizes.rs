//! The Usage page's sizes at a window size ("Fluid rules (Usage)" and the Usage frames per
//! class): how meters are arranged, the waffle's pitch and the number's size, the gaps, and
//! how the other providers are laid out. Pure.

use waffle::fluid::{clamp_vw, is_short, page_padding, Class};

/// How a meter is arranged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Arrangement {
    /// Name, waffle, then the number and caption under it; `roomy` is the wide+ rhythm (16
    /// between, 16 above the number) rather than the tighter one (12 and 8).
    Stacked {
        /// The wide+ rhythm.
        roomy: bool,
    },
    /// The name on top, the waffle with the number and caption beside it (medium).
    Side,
    /// One row: a small waffle, then the name, number and caption (compact cards).
    Small,
}

/// How "Other providers" is laid out.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Others {
    /// A list of rows (compact).
    List,
    /// A grid of this many columns.
    Grid(usize),
}

/// Every size the overview uses at one window size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizes {
    /// The layout class.
    pub class: Class,
    /// The page's side padding.
    pub pad: f32,
    /// Above "Usage at a glance".
    pub top: f32,
    /// Between the page's blocks.
    pub gap: f32,
    /// The meters' arrangement.
    pub arrangement: Arrangement,
    /// The waffle's pitch.
    pub pitch: f32,
    /// The big number (and a balance's amount).
    pub number: f32,
    /// Between a provider's two meters.
    pub meter_gap: f32,
    /// Between the two plan providers.
    pub provider_gap: f32,
    /// The other providers.
    pub others: Others,
    /// Between the other providers.
    pub others_gap: f32,
    /// Above the other providers' rule.
    pub others_top: f32,
}

impl Sizes {
    /// The sizes for a `width` × `height` window.
    pub fn at(width: f32, height: f32) -> Self {
        let class = Class::of(width);
        let short = is_short(height);
        let pad = page_padding(width);
        let mut sizes = match class {
            Class::Compact => Self {
                class,
                pad,
                top: 12.0,
                gap: 16.0,
                arrangement: Arrangement::Small,
                pitch: clamp_vw(6.0, 0.625, 4.0, 8.0, width),
                number: clamp_vw(32.0, 5.0, 16.0, 40.0, width),
                meter_gap: 0.0,
                provider_gap: 16.0,
                others: Others::List,
                others_gap: 0.0,
                others_top: 8.0,
            },
            Class::Medium => Self {
                class,
                pad,
                top: 32.0,
                gap: 24.0,
                arrangement: Arrangement::Side,
                pitch: clamp_vw(8.0, 2.0, -2.4, 12.0, width),
                number: clamp_vw(40.0, 12.0, -22.4, 64.0, width),
                meter_gap: 20.0,
                provider_gap: 32.0,
                others: Others::Grid(2),
                others_gap: 32.0,
                others_top: 16.0,
            },
            Class::Wide => Self {
                class,
                pad,
                top: 40.0,
                gap: 24.0,
                arrangement: Arrangement::Stacked { roomy: false },
                pitch: clamp_vw(16.0, 2.0, -1.4, 24.0, width),
                number: clamp_vw(48.0, 4.2, 10.0, 64.0, width),
                meter_gap: clamp_vw(32.0, 10.0, -96.0, 48.0, width),
                provider_gap: 48.0,
                others: Others::Grid(3),
                others_gap: 32.0,
                others_top: 24.0,
            },
            Class::WidePlus => Self {
                class,
                pad,
                top: 56.0,
                gap: 24.0,
                arrangement: Arrangement::Stacked { roomy: true },
                pitch: clamp_vw(16.0, 2.0, -1.4, 24.0, width),
                number: clamp_vw(48.0, 4.2, 10.0, 64.0, width),
                meter_gap: clamp_vw(32.0, 10.0, -96.0, 48.0, width),
                provider_gap: 48.0,
                others: Others::Grid(4),
                others_gap: 48.0,
                others_top: 32.0,
            },
        };
        if short {
            // A short window: page top 16, gaps 12, a medium pitch of 10 at most and a number
            // of 48 at most.
            sizes.top = 16.0;
            sizes.gap = 12.0;
            sizes.number = sizes.number.min(48.0);
            if class == Class::Medium {
                sizes.pitch = sizes.pitch.min(10.0);
            }
        }
        sizes
    }

    /// Whether a waffle at this pitch keeps its level marks (they go under 8 px).
    pub fn marks(&self) -> bool {
        self.pitch >= 8.0
    }
}

/// Where a provider's page puts its history.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DetailLayout {
    /// Beside the meters, behind a rule (wide and up).
    Beside,
    /// Under the meters, behind a rule, with the meter choice labelled (medium).
    Below,
    /// Under side meters; the name moves into the header (compact).
    Compact,
}

/// A provider page's sizes at one window size ("Provider detail" per class).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DetailSizes {
    /// The layout.
    pub layout: DetailLayout,
    /// The page's side padding.
    pub pad: f32,
    /// Above the first block.
    pub top: f32,
    /// The name's size and line height (in the header when compact).
    pub title: (f32, f32),
    /// The meters' arrangement, pitch and number size.
    pub meters: (Arrangement, f32, f32),
    /// The chart's height.
    pub chart: f32,
    /// The chart keeps three words a side.
    pub narrow: bool,
    /// The meter field's width.
    pub field: f32,
}

impl DetailSizes {
    /// The sizes for a `width` px wide window.
    pub fn at(width: f32) -> Self {
        let pad = page_padding(width);
        match Class::of(width) {
            Class::Compact => Self {
                layout: DetailLayout::Compact,
                pad,
                top: 16.0,
                title: (24.0, 28.0),
                meters: (Arrangement::Side, 12.0, 64.0),
                chart: 180.0,
                narrow: true,
                field: 112.0,
            },
            Class::Medium => Self {
                layout: DetailLayout::Below,
                pad,
                top: 32.0,
                title: (40.0, 44.0),
                meters: (Arrangement::Stacked { roomy: true }, 24.0, 64.0),
                chart: 200.0,
                narrow: false,
                field: 128.0,
            },
            Class::Wide | Class::WidePlus => Self {
                layout: DetailLayout::Beside,
                pad,
                top: 40.0,
                title: (48.0, 56.0),
                meters: (Arrangement::Stacked { roomy: false }, 16.0, 48.0),
                chart: 240.0,
                narrow: false,
                field: 112.0,
            },
        }
    }
}

/// The first-run screen's sizes: a centred 560 px column with the page's padding.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FirstRunSizes {
    /// One column with Continue as a footer that stays in view.
    pub compact: bool,
    /// The side padding.
    pub pad: f32,
    /// Above the heading.
    pub top: f32,
    /// The heading's size.
    pub title: f32,
    /// Its line.
    pub title_line: f32,
    /// Between the column's sections.
    pub gap: f32,
    /// Above "Providers", under its rule.
    pub providers_top: f32,
    /// Above Start at login, under its rule.
    pub login_top: f32,
}

impl FirstRunSizes {
    /// The column, without its padding.
    pub const COLUMN: f32 = 560.0;

    /// The sizes of a window `width` × `height`: the design's 56 above a 48 px heading from
    /// medium up; compact and short windows tighten both.
    pub fn at(width: f32, height: f32) -> Self {
        let compact = Class::of(width) == Class::Compact;
        let (title, title_line) = match (is_short(height), compact) {
            (true, _) => (32.0, 36.0),
            (false, true) => (40.0, 44.0),
            (false, false) => (48.0, 56.0),
        };
        let (top, gap, providers_top, login_top) = if compact { (24.0, 20.0, 12.0, 16.0) } else { (56.0, 24.0, 16.0, 20.0) };
        Self { compact, pad: page_padding(width), top, title, title_line, gap, providers_top, login_top }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round(n: f32) -> f32 {
        (n * 10.0).round() / 10.0
    }

    #[test]
    fn each_class_matches_its_frame() {
        let wide = Sizes::at(1024.0, 768.0);
        assert_eq!((round(wide.pitch), wide.number.round(), wide.meter_gap, wide.others), (19.1, 53.0, 32.0, Others::Grid(3)));
        let plus = Sizes::at(1440.0, 900.0);
        assert_eq!((plus.pitch, plus.number, plus.meter_gap, plus.pad, plus.others), (24.0, 64.0, 48.0, 72.0, Others::Grid(4)));
        let medium = Sizes::at(720.0, 800.0);
        assert_eq!((medium.pitch, medium.number, medium.arrangement), (12.0, 64.0, Arrangement::Side));
        let compact = Sizes::at(480.0, 720.0);
        assert_eq!((compact.pitch, compact.number, compact.others), (7.0, 40.0, Others::List));
        assert!(!Sizes::at(320.0, 640.0).marks());
    }

    #[test]
    fn the_provider_page_moves_its_history_per_class() {
        assert_eq!(DetailSizes::at(1024.0).layout, DetailLayout::Beside);
        assert_eq!((DetailSizes::at(720.0).layout, DetailSizes::at(720.0).chart), (DetailLayout::Below, 200.0));
        assert!(DetailSizes::at(480.0).narrow);
    }

    #[test]
    fn a_short_window_tightens() {
        let short = Sizes::at(720.0, 480.0);
        assert_eq!((short.top, short.gap, short.pitch, short.number), (16.0, 12.0, 10.0, 48.0));
    }

    #[test]
    fn the_first_run_column_breathes_with_the_width() {
        let wide = FirstRunSizes::at(1024.0, 789.0);
        assert!(!wide.compact);
        assert_eq!((wide.pad, wide.top, wide.title, wide.title_line), (page_padding(1024.0), 56.0, 48.0, 56.0));
        let compact = FirstRunSizes::at(360.0, 640.0);
        assert!(compact.compact);
        assert_eq!((compact.top, compact.title), (24.0, 40.0));
        assert_eq!(FirstRunSizes::at(1024.0, 500.0).title, 32.0);
    }
}
