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
    /// Under the last block.
    pub bottom: f32,
    /// Between the page's blocks.
    pub gap: f32,
    /// The meters' arrangement.
    pub arrangement: Arrangement,
    /// The waffle's pitch.
    pub pitch: f32,
    /// The big number (and a balance's amount).
    pub number: f32,
    /// A balance's amount: the number, except that a medium window's balance grows faster than
    /// its meters' number (40 at 520, 56 at 720, 64 from 800), as the design draws it.
    pub balance: f32,
    /// Between a provider's two meters.
    pub meter_gap: f32,
    /// Between the two plan providers.
    pub provider_gap: f32,
    /// A compact card's side padding (12 under 360 px, where the card would crowd).
    pub card_pad: f32,
    /// The other providers.
    pub others: Others,
    /// Between the other providers.
    pub others_gap: f32,
    /// Above the other providers' rule.
    pub others_top: f32,
    /// Under the other providers' rule.
    pub others_pad: f32,
    /// Between "Other providers" and the grid.
    pub others_heading_gap: f32,
    /// The freshness line drops its "Updated" (a 320 px card, a medium header under 640 px).
    pub short_words: bool,
}

/// Under this width a compact window tightens its card and header ("tight").
const TIGHT: f32 = 360.0;
/// Under this width a medium header has no room for "Updated".
const MEDIUM_SHORT_WORDS: f32 = 640.0;
/// From this width the meters take the wide+ rhythm (16 between, 16 above the number); the
/// design shows the tighter one at 1280 and the roomy one at 1440.
const ROOMY: f32 = 1360.0;

/// Whether a window `width` px wide drops "Updated" from the freshness line: a compact card
/// under 360 px and a medium header under 640 px have no room for it ("1 min ago").
pub fn short_words(width: f32) -> bool {
    match Class::of(width) {
        Class::Compact => width < TIGHT,
        Class::Medium => width < MEDIUM_SHORT_WORDS,
        Class::Wide | Class::WidePlus => false,
    }
}

/// The freshness line's words at a width that has `short` room: "Updated 1 min ago" becomes
/// "1 min ago"; the stale line keeps its words, which say what is wrong.
pub fn fit_freshness(text: &str, short: bool) -> &str {
    if short {
        text.strip_prefix("Updated ").unwrap_or(text)
    } else {
        text
    }
}

/// A size that follows the width between limits, on whole pixels as the design draws it
/// (gaps, and the big number: 53 at 1024, 64 at 1279).
fn space(min: f32, vw: f32, offset: f32, max: f32, width: f32) -> f32 {
    clamp_vw(min, vw, offset, max, width).round()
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
                bottom: 24.0,
                gap: 16.0,
                arrangement: Arrangement::Small,
                pitch: clamp_vw(6.0, 0.625, 4.0, 8.0, width),
                number: space(32.0, 5.0, 16.0, 40.0, width),
                balance: 0.0,
                meter_gap: 0.0,
                provider_gap: 16.0,
                card_pad: if width < TIGHT { 12.0 } else { 16.0 },
                others: Others::List,
                others_gap: 0.0,
                others_top: 8.0,
                others_pad: 0.0,
                others_heading_gap: 0.0,
                short_words: short_words(width),
            },
            // 520 → 720: top 24 → 32 (36 at 899), gaps 20 → 24, meters 16 → 20 apart.
            Class::Medium => Self {
                class,
                pad,
                top: space(24.0, 4.0, 3.2, 36.0, width),
                bottom: 32.0,
                gap: space(20.0, 2.0, 9.6, 24.0, width),
                arrangement: Arrangement::Side,
                pitch: clamp_vw(8.0, 2.0, -2.4, 12.0, width),
                number: space(40.0, 12.0, -22.4, 64.0, width),
                balance: 0.0,
                meter_gap: space(16.0, 2.0, 5.6, 20.0, width),
                provider_gap: 32.0,
                card_pad: 16.0,
                others: Others::Grid(2),
                others_gap: 32.0,
                others_top: space(12.0, 2.0, 1.6, 16.0, width),
                others_pad: space(20.0, 2.0, 9.6, 24.0, width),
                others_heading_gap: 20.0,
                short_words: short_words(width),
            },
            // 900 → 1279: top 36 → 48.
            Class::Wide => Self {
                class,
                pad,
                top: space(36.0, 3.2, 7.2, 48.0, width),
                bottom: 40.0,
                gap: 24.0,
                arrangement: Arrangement::Stacked { roomy: false },
                pitch: clamp_vw(16.0, 2.0, -1.4, 24.0, width),
                number: space(48.0, 4.2, 10.0, 64.0, width),
                balance: 0.0,
                meter_gap: space(32.0, 10.0, -96.0, 48.0, width),
                provider_gap: 48.0,
                card_pad: 16.0,
                others: Others::Grid(3),
                others_gap: 32.0,
                others_top: 24.0,
                others_pad: 24.0,
                others_heading_gap: 20.0,
                short_words: false,
            },
            // 1280 → 1440: top 48 → 56, the others 24 → 32 below the meters, 32 → 48 apart.
            Class::WidePlus => Self {
                class,
                pad,
                top: space(48.0, 5.0, -16.0, 56.0, width),
                bottom: 40.0,
                gap: 24.0,
                arrangement: Arrangement::Stacked { roomy: width >= ROOMY },
                pitch: clamp_vw(16.0, 2.0, -1.4, 24.0, width),
                number: space(48.0, 4.2, 10.0, 64.0, width),
                balance: 0.0,
                meter_gap: space(32.0, 10.0, -96.0, 48.0, width),
                provider_gap: 48.0,
                card_pad: 16.0,
                others: Others::Grid(4),
                others_gap: space(32.0, 10.0, -96.0, 48.0, width),
                others_top: space(24.0, 5.0, -40.0, 32.0, width),
                others_pad: 24.0,
                others_heading_gap: space(20.0, 2.5, -12.0, 24.0, width),
                short_words: false,
            },
        };
        if short {
            // A short window ("720×480 short"): page top and bottom 16, gaps 12, a medium
            // pitch of 10 at most and a number of 48 at most; the other providers fall below
            // the fold, 8 under the meters.
            sizes.top = 16.0;
            sizes.bottom = 16.0;
            sizes.gap = 12.0;
            sizes.number = sizes.number.min(48.0);
            if class == Class::Medium {
                sizes.pitch = sizes.pitch.min(10.0);
                sizes.meter_gap = 12.0;
            }
            sizes.others_top = sizes.others_top.min(8.0);
            sizes.others_pad = sizes.others_pad.min(16.0);
            sizes.others_heading_gap = sizes.others_heading_gap.min(12.0);
        }
        sizes.balance = if class == Class::Medium && sizes.number >= 64.0 { space(40.0, 8.0, -1.6, 64.0, width) } else { sizes.number };
        sizes
    }

    /// Whether a waffle at this pitch keeps its level marks (they go under 8 px).
    pub fn marks(&self) -> bool {
        self.pitch >= 8.0
    }
}

/// How many columns a plan provider's stacked meters take in its half of the page: two side
/// by side, as Claude's and Codex's windows sit; a provider with more windows (Antigravity's
/// four) wraps into rows of two, because four waffles at the stacked pitch overflow a half
/// page and would be drawn over each other.
pub fn meter_columns(meters: usize) -> u16 {
    if meters <= 1 {
        1
    } else {
        2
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
        // "first-run title: clamp(40px, 2vw + 30px, 48px)"; its line goes 44 → 56 with it.
        let (title, title_line) = if is_short(height) {
            (32.0, 36.0)
        } else {
            let title = clamp_vw(40.0, 2.0, 30.0, 48.0, width);
            (title, 44.0 + (title - 40.0) * 1.5)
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
        assert_eq!((round(wide.pitch), wide.number, wide.meter_gap, wide.others), (19.1, 53.0, 32.0, Others::Grid(3)));
        let plus = Sizes::at(1440.0, 900.0);
        assert_eq!((plus.pitch, plus.number, plus.meter_gap, plus.pad, plus.others), (24.0, 64.0, 48.0, 72.0, Others::Grid(4)));
        let medium = Sizes::at(720.0, 800.0);
        assert_eq!((medium.pitch, medium.number, medium.arrangement), (12.0, 64.0, Arrangement::Side));
        let compact = Sizes::at(480.0, 720.0);
        assert_eq!((compact.pitch, compact.number, compact.others), (7.0, 40.0, Others::List));
        assert!(!Sizes::at(320.0, 640.0).marks());
    }

    #[test]
    fn each_edge_resolves_to_its_frame() {
        let edge = |w: f32| Sizes::at(w, 900.0);
        let (min, max) = (edge(520.0), edge(899.0));
        assert_eq!((min.pad, min.top, min.gap, min.meter_gap, min.others_top, min.others_pad, min.bottom), (16.0, 24.0, 20.0, 16.0, 12.0, 20.0, 32.0));
        assert_eq!((max.pad, max.top, max.gap, max.meter_gap, max.others_top, max.others_pad), (39.0, 36.0, 24.0, 20.0, 16.0, 24.0));
        let (wide, last) = (edge(900.0), edge(1279.0));
        assert_eq!((wide.pad, wide.top, wide.number, wide.others), (39.0, 36.0, 48.0, Others::Grid(3)));
        assert_eq!((last.pad, last.top, last.number, last.meter_gap), (66.0, 48.0, 64.0, 32.0));
        let plus = edge(1280.0);
        assert_eq!((plus.top, plus.others_top, plus.others_gap, plus.others_heading_gap, plus.others), (48.0, 24.0, 32.0, 20.0, Others::Grid(4)));
        assert_eq!(plus.arrangement, Arrangement::Stacked { roomy: false });
        assert_eq!(edge(1440.0).arrangement, Arrangement::Stacked { roomy: true });
        let (tight, tall) = (Sizes::at(320.0, 640.0), Sizes::at(400.0, 1000.0));
        assert_eq!((tight.card_pad, tight.pitch, tight.number, tight.short_words), (12.0, 6.0, 32.0, true));
        assert_eq!((tall.card_pad, tall.pitch, tall.number, tall.short_words), (16.0, 6.5, 36.0, false));
    }

    #[test]
    fn narrow_headers_drop_updated() {
        assert!(short_words(520.0) && !short_words(720.0) && !short_words(519.0) && short_words(320.0));
        assert_eq!(fit_freshness("Updated 1 min ago", true), "1 min ago");
        assert_eq!(fit_freshness("Last good read 2h 05m ago", true), "Last good read 2h 05m ago");
        assert_eq!(fit_freshness("Updated 1 min ago", false), "Updated 1 min ago");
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
        assert_eq!((short.pad, short.meter_gap, short.others_top, short.others_pad, short.bottom), (26.0, 12.0, 8.0, 16.0, 16.0));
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
        let medium = FirstRunSizes::at(720.0, 800.0);
        assert_eq!((medium.title.round(), medium.title_line.round()), (44.0, 51.0));
    }

    #[test]
    fn a_provider_with_four_windows_wraps_its_meters_into_rows_of_two() {
        assert_eq!(meter_columns(4), 2, "Antigravity's four waffles sit two by two");
        assert_eq!(meter_columns(3), 2);
        assert_eq!(meter_columns(2), 2);
        assert_eq!(meter_columns(1), 1);
        assert_eq!(meter_columns(0), 1);
    }
}
