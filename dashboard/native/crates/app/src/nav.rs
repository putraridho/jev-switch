//! The header's nav: the pages, how they map onto the views that draw them, and how the
//! header is laid out on each (pure: sizes and words, no GPUI).
//!
//! The design draws two headers. Usage, Chat and Settings share "Usage · Chat · Settings"
//! (the Header frames and every Settings frame); the agents monitor's frames (01–06) add an
//! Agents pill and the "◆ 2 waiting for you" line. The board is where several sessions are
//! watched at once, and a key alone hid it from everyone who did not know the key, so every
//! header from medium up carries the Agents pill too; a compact one (four don't fit in 320)
//! keeps the three and adds the board's segment only while the board is on screen. The
//! waiting line stays the monitor's.

use waffle::fluid::{content_edge, header_height, Class};

/// A page of the app.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Page {
    /// Plan usage per provider.
    Usage,
    /// The current chat, with the agents rail and the peek.
    Chat,
    /// The overview board of every agent.
    Agents,
    /// Settings.
    Settings,
}

impl Page {
    /// Every page, in the monitor's pill order.
    pub const ALL: [Self; 4] = [Self::Usage, Self::Chat, Self::Agents, Self::Settings];

    /// The segments of a compact header: the board's is added only while it is on screen.
    pub const COMPACT: [Self; 3] = [Self::Usage, Self::Chat, Self::Settings];

    /// The pill's label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Usage => "Usage",
            Self::Chat => "Chat",
            Self::Agents => "Agents",
            Self::Settings => "Settings",
        }
    }
}

/// Which view draws the window's body. Agents is the agents monitor (its board, or its rail
/// and peek once an agent is opened there); Chat is the conversation.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Section {
    /// Usage.
    Usage,
    /// The agents monitor: its board, or its rail and peek.
    #[default]
    Monitor,
    /// Settings.
    Settings,
    /// Chat: the conversation.
    Chat,
}

impl Section {
    /// The view that draws `page`.
    pub fn of(page: Page) -> Self {
        match page {
            Page::Usage => Self::Usage,
            Page::Chat => Self::Chat,
            Page::Agents => Self::Monitor,
            Page::Settings => Self::Settings,
        }
    }

    /// The pill to light; the monitor lights Agents whether it shows its board or not.
    pub fn active(self, _board: bool) -> Page {
        match self {
            Self::Usage => Page::Usage,
            Self::Settings => Page::Settings,
            Self::Chat => Page::Chat,
            Self::Monitor => Page::Agents,
        }
    }
}

/// The warning legend left of the spacer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Legend {
    /// None (compact, and the monitor).
    None,
    /// Usage at medium: the drawn mark alone, in a 24 box.
    Mark,
    /// Usage from wide: the drawn mark and "80% warning mark" (13/500).
    MarkWords,
    /// Settings at medium under 720: the "◀" glyph alone.
    Glyph,
    /// Settings from 720: "◀ 80% warning mark" as text (13/400).
    GlyphWords,
}

/// How fresh Usage's readings are, right of the spacer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Freshness {
    /// Not shown.
    None,
    /// Usage: the freshness line, `gap` to the refresh button, which sits `button_gap` from
    /// the pills.
    Button {
        /// From the line to the button.
        gap: f32,
        /// From the button to the pills.
        button_gap: f32,
    },
    /// Settings from 900: the line, then "↻" 14 after it, 12 more before the pills.
    Glyph,
}

/// What the pages are drawn as.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Nav {
    /// Pills 4 apart, fully round.
    Pills {
        /// The pill's height.
        height: f32,
        /// Its side padding.
        pad: f32,
        /// The label's size.
        size: f32,
        /// Whether the label is medium (500) rather than regular.
        medium: bool,
    },
    /// A segmented control on a chip (compact).
    Segments {
        /// A segment's side padding.
        pad: f32,
        /// The gap between segments.
        gap: f32,
        /// Whether the segments not chosen are medium (500) too.
        medium: bool,
    },
}

/// The waiting line ("◆ 2 waiting for you  Ctrl J").
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Waiting {
    /// Not shown.
    None,
    /// "◆ 2" (under wide).
    Short,
    /// "◆ 2 waiting for you" and its key.
    Full,
}

/// The header's layout on one page at one window size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeaderLayout {
    /// The row's height.
    pub height: f32,
    /// The left padding.
    pub pad_left: f32,
    /// The right padding.
    pub pad_right: f32,
    /// The gap after the brand (to the waiting line or the legend).
    pub gap: f32,
    /// The waiting line.
    pub waiting: Waiting,
    /// The warning legend.
    pub legend: Legend,
    /// The freshness line.
    pub freshness: Freshness,
    /// The pages, left to right.
    pub pages: &'static [Page],
    /// How they are drawn.
    pub nav: Nav,
}

impl HeaderLayout {
    /// The header of `section` in a `width` × `height` window; `short` as `fluid::is_short`.
    pub fn of(section: Section, width: f32, short: bool) -> Self {
        let class = Class::of(width);
        let compact = class == Class::Compact;
        let height = header_height(class, short);
        let wide = class >= Class::Wide;
        // Usage, Chat and Settings: the "Usage · Chat · Settings" pills.
        let shared_pills = Nav::Pills { height: if short { 28.0 } else { 32.0 }, pad: 13.0, size: 14.0, medium: false };
        match section {
            // "Header · compact, medium, wide": the drawn mark and the freshness button. From
            // medium up the brand and the pills sit where every other page has them, so the
            // tab bar does not move when you switch to Usage; compact keeps the page's edges.
            Section::Usage => {
                let (pad, gap, legend, freshness, nav) = match class {
                    Class::Compact => (
                        content_edge(width),
                        12.0,
                        Legend::None,
                        Freshness::None,
                        Nav::Segments { pad: if width < 360.0 { 8.0 } else { 12.0 }, gap: 0.0, medium: true },
                    ),
                    Class::Medium => (24.0, 12.0, Legend::Mark, Freshness::Button { gap: 12.0, button_gap: 12.0 }, shared_pills),
                    _ => (24.0, 32.0, Legend::MarkWords, Freshness::Button { gap: 24.0, button_gap: 8.0 }, shared_pills),
                };
                let pages: &'static [Page] = if class == Class::Compact { &Page::COMPACT } else { &Page::ALL };
                Self { height, pad_left: pad, pad_right: pad, gap, waiting: Waiting::None, legend, freshness, pages, nav }
            }
            // Every Settings frame's header.
            Section::Settings => {
                if compact {
                    let nav = Nav::Segments { pad: if width < 400.0 { 9.0 } else { 12.0 }, gap: 2.0, medium: false };
                    return Self { height, pad_left: 14.0, pad_right: 10.0, gap: 16.0, waiting: Waiting::None, legend: Legend::None, freshness: Freshness::None, pages: &Page::COMPACT, nav };
                }
                let legend = if width >= 720.0 { Legend::GlyphWords } else { Legend::Glyph };
                let freshness = if wide { Freshness::Glyph } else { Freshness::None };
                Self { height, pad_left: 24.0, pad_right: 24.0, gap: 16.0, waiting: Waiting::None, legend, freshness, pages: &Page::ALL, nav: shared_pills }
            }
            // ChatFluid's header: the "◀ 80% warning mark" legend from 720, 24 apart.
            Section::Chat => {
                if compact {
                    let nav = Nav::Segments { pad: if width < 400.0 { 9.0 } else { 12.0 }, gap: 2.0, medium: false };
                    return Self { height, pad_left: 16.0, pad_right: 12.0, gap: 24.0, waiting: Waiting::None, legend: Legend::None, freshness: Freshness::None, pages: &Page::COMPACT, nav };
                }
                let legend = if width >= 720.0 { Legend::GlyphWords } else { Legend::Glyph };
                Self { height, pad_left: 24.0, pad_right: 24.0, gap: 24.0, waiting: Waiting::None, legend, freshness: Freshness::None, pages: &Page::ALL, nav: shared_pills }
            }
            // Frames 01–06: the waiting line and the Agents pill.
            Section::Monitor => {
                let waiting = if wide { Waiting::Full } else { Waiting::Short };
                if compact {
                    let nav = Nav::Segments { pad: if width < 400.0 { 9.0 } else { 12.0 }, gap: 2.0, medium: false };
                    return Self { height, pad_left: 14.0, pad_right: 10.0, gap: 12.0, waiting, legend: Legend::None, freshness: Freshness::None, pages: &Page::COMPACT, nav };
                }
                Self { height, pad_left: 24.0, pad_right: 24.0, gap: 24.0, waiting, legend: Legend::None, freshness: Freshness::None, pages: &Page::ALL, nav: shared_pills }
            }
        }
    }

    /// The pages shown when `active` is lit: a compact monitor keeps the board's segment only
    /// while the board is on screen (four don't fit in 320).
    pub fn shown(&self, active: Page) -> impl Iterator<Item = Page> + '_ {
        let segments = matches!(self.nav, Nav::Segments { .. });
        self.pages.iter().copied().chain((segments && active == Page::Agents).then_some(Page::Agents))
    }
}

/// The Settings legend in words, after the glyph: "◀ 80% warning mark".
pub fn legend_words(warn_at: u8, with_words: bool) -> String {
    if with_words {
        format!("◀ {warn_at}% warning mark")
    } else {
        "◀".to_owned()
    }
}

/// The waiting line's words: "2" short, "2 waiting for you" in full.
pub fn waiting_words(waiting: usize, style: Waiting) -> String {
    match style {
        Waiting::Full => format!("{waiting} waiting for you"),
        Waiting::Short | Waiting::None => waiting.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_lights_its_own_pill() {
        for page in Page::ALL {
            assert_eq!(Section::of(page).active(page == Page::Agents), page);
        }
    }

    #[test]
    fn every_page_shows_the_agents_pill_and_only_the_monitor_the_waiting_line() {
        let monitor = HeaderLayout::of(Section::Monitor, 1440.0, false);
        assert_eq!(monitor.pages, &Page::ALL);
        assert_eq!(monitor.waiting, Waiting::Full);
        for section in [Section::Usage, Section::Settings, Section::Chat] {
            for width in [720.0, 1024.0, 1440.0] {
                let header = HeaderLayout::of(section, width, false);
                assert!(header.shown(Page::Chat).any(|p| p == Page::Agents), "{section:?} at {width}: the board has a pill");
                assert_eq!(header.waiting, Waiting::None);
            }
            let compact = HeaderLayout::of(section, 320.0, false);
            assert_eq!(compact.shown(Page::Chat).count(), 3, "four don't fit in 320");
            assert_eq!(compact.shown(Page::Agents).last(), Some(Page::Agents));
        }
    }

    #[test]
    fn settings_shows_the_legend_from_medium_and_the_freshness_from_wide() {
        let at = |w: f32| HeaderLayout::of(Section::Settings, w, false);
        assert_eq!([at(360.0).legend, at(520.0).legend, at(720.0).legend], [Legend::None, Legend::Glyph, Legend::GlyphWords]);
        assert_eq!([at(899.0).freshness, at(900.0).freshness], [Freshness::None, Freshness::Glyph]);
        assert_eq!((at(320.0).pad_left, at(320.0).pad_right, at(320.0).height), (14.0, 10.0, 44.0));
        assert_eq!(HeaderLayout::of(Section::Settings, 720.0, true).height, 40.0);
    }

    #[test]
    fn the_tab_bar_stays_put_when_you_switch_pages() {
        for (width, short) in [(720.0, false), (1024.0, false), (1440.0, false), (1920.0, false), (1024.0, true)] {
            let at = |section| {
                let h = HeaderLayout::of(section, width, short);
                (h.pad_left, h.pad_right, h.nav)
            };
            let chat = at(Section::Chat);
            for section in [Section::Usage, Section::Settings, Section::Monitor] {
                assert_eq!(at(section), chat, "{section:?} at {width}, short {short}");
            }
        }
    }

    #[test]
    fn compact_segments_tighten_in_narrow_windows() {
        let pad = |section, w| match HeaderLayout::of(section, w, false).nav {
            Nav::Segments { pad, .. } => pad,
            Nav::Pills { .. } => 0.0,
        };
        assert_eq!([pad(Section::Usage, 320.0), pad(Section::Usage, 360.0)], [8.0, 12.0]);
        assert_eq!([pad(Section::Settings, 399.0), pad(Section::Settings, 400.0)], [9.0, 12.0]);
    }

    #[test]
    fn a_compact_monitor_shows_the_board_segment_only_on_the_board() {
        let header = HeaderLayout::of(Section::Monitor, 360.0, false);
        assert_eq!(header.shown(Page::Chat).count(), 3);
        assert_eq!(header.shown(Page::Agents).last(), Some(Page::Agents));
    }

    #[test]
    fn the_words_follow_the_warning_level() {
        assert_eq!(legend_words(75, true), "◀ 75% warning mark");
        assert_eq!(legend_words(80, false), "◀");
        assert_eq!(waiting_words(2, Waiting::Full), "2 waiting for you");
        assert_eq!(waiting_words(2, Waiting::Short), "2");
    }
}
