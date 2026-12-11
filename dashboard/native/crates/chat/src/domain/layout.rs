//! Chat's layout at every window size ("Fluid rules" and "Resizable"): which side panels show
//! and how wide, the conversation's padding and reading column, the type sizes and the
//! composer's toolbar. Pure: the window's size (and zoom) and the remembered panel widths in,
//! numbers out.
//!
//! Classes: compact under 520, medium 520–899, wide 900–1279, wide+ from 1280; short when
//! 560 px tall or less. The sessions column (wide+) and the usage rail (wide, wide+) resize
//! with a splitter between their limits; the chat panel keeps at least [`CHAT_MIN`].

use waffle::fluid::{clamp_vw, header_height, is_short, Class};
use waffle::split::{Limits, Split, Stored};

/// The narrowest the chat panel gets beside its side panels.
pub const CHAT_MIN: f32 = 400.0;
/// The sessions column's limits (wide+); it folds into the icon column.
pub const SESSIONS: Limits = Limits { min: 200.0, max: 420.0, folds: true };
/// The usage rail's limits (wide and wide+); folded, the head's Usage button opens it.
pub const RAIL: Limits = Limits { min: 240.0, max: 520.0, folds: true };
/// The icon column (Sessions, New, Search) where the sessions column is not shown at wide.
pub const ICON_COLUMN: f32 = 48.0;
/// The strip of mini waffles where the rail would be at medium.
pub const USAGE_STRIP: f32 = 56.0;
/// The side slot's limits (wide and wide+): a panel another context draws in the rail's place,
/// such as the side pane (app preview, files) or a side chat.
pub const SIDE: Limits = Limits { min: 420.0, max: 1200.0, folds: false };
/// The side slot's default width.
pub const SIDE_DEFAULT: f32 = 620.0;
/// The most of the window the side slot takes.
pub const SIDE_SHARE: f32 = 0.6;
/// The widest the reading column gets, centred in the conversation.
pub const READING_MAX: f32 = 760.0;
/// The speaker sits in a gutter beside the turn from this column width up.
pub const GUTTER_FROM: f32 = 640.0;
/// The speaker gutter's width.
pub const GUTTER: f32 = 120.0;

/// The window as Chat lays it out: its size in px and the zoom (2 at 200 %). A zoomed window
/// lays out at its size divided by the zoom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    /// Width in window px.
    pub width: f32,
    /// Height in window px.
    pub height: f32,
    /// The zoom, 1 at 100 %.
    pub zoom: f32,
}

impl Viewport {
    /// A window `width` × `height` at 100 %.
    pub fn new(width: f32, height: f32) -> Self {
        Self { width, height, zoom: 1.0 }
    }

    /// The size the layout sees: the window's divided by the zoom.
    pub fn logical(self) -> (f32, f32) {
        let zoom = if self.zoom > 0.0 { self.zoom } else { 1.0 };
        (self.width / zoom, self.height / zoom)
    }
}

/// The side panels' remembered sizes (`Settings.panels`: `chat_sidebar`, `chat_rail`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PanelSizes {
    /// The sessions column.
    pub sessions: Stored,
    /// The usage rail.
    pub rail: Stored,
}

/// One of Chat's two resizable panels.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Panel {
    /// The sessions column, left.
    Sessions,
    /// The usage rail, right.
    Rail,
}

impl Panel {
    /// The panel's limits.
    pub fn limits(self) -> Limits {
        match self {
            Self::Sessions => SESSIONS,
            Self::Rail => RAIL,
        }
    }

    /// Its name, as its handle is read out ("Resize sessions column").
    pub fn label(self) -> &'static str {
        match self {
            Self::Sessions => "Sessions column",
            Self::Rail => "Usage rail",
        }
    }
}

impl PanelSizes {
    /// The remembered size of `panel`.
    pub fn of(&self, panel: Panel) -> Stored {
        match panel {
            Panel::Sessions => self.sessions,
            Panel::Rail => self.rail,
        }
    }

    /// The sizes with `panel`'s replaced.
    pub fn with(self, panel: Panel, stored: Stored) -> Self {
        match panel {
            Panel::Sessions => Self { sessions: stored, ..self },
            Panel::Rail => Self { rail: stored, ..self },
        }
    }
}

/// Where the sessions live at this width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sessions {
    /// A column of this width (wide+), resizable.
    Column(f32),
    /// The 48 px icon column (wide, or wide+ with the column folded).
    Icons,
    /// Behind the Sessions button, a full-height drawer this wide (compact, medium).
    Drawer(f32),
}

/// Where the usage rail lives at this width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rail {
    /// A column of this width (wide, wide+), resizable.
    Column(f32),
    /// Folded away at wide or wide+: the head's Usage button opens it as a drawer.
    Folded,
    /// The 56 px strip of mini waffles (medium); it opens the rail as an overlay.
    Strip,
    /// Behind the top bar's Usage button, a bottom sheet (compact).
    Sheet,
    /// The side slot is open in the rail's place (wide, wide+), this wide; the sessions fold
    /// to the icon column to make room.
    Side(f32),
}

/// The composer's toolbar, by the composer's width.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Toolbar {
    /// 720 and up: one row with the mode's help.
    Full,
    /// 600–719: one row without the help.
    Inline,
    /// 440–599: two rows (Model, Orchestrate and the drop hint on the second).
    Wrap,
    /// Compact: + · mode select · ⋯ · Send.
    Menu,
    /// Under 440 beside the panels (the 520 edge): + · Ask Edit Plan Auto · ⋯ · Send.
    Modes,
}

impl Toolbar {
    /// One row with the model and Orchestrate in the ⋯ menu: the tray and the text box
    /// take their compact measures.
    pub fn narrow(self) -> bool {
        matches!(self, Self::Menu | Self::Modes)
    }
}

/// A splitter's place and state: on the panel edge `x` px from the left of the panels' row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Handle {
    /// The panel it resizes.
    pub panel: Panel,
    /// The edge's distance from the left.
    pub x: f32,
    /// What the panel shows.
    pub split: Split,
    /// The widest the panel may be now.
    pub max: f32,
}

/// Every number Chat's screen is laid out with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChatLayout {
    /// The layout class.
    pub class: Class,
    /// 560 px tall or less.
    pub short: bool,
    /// The width laid out (the window's over the zoom).
    pub width: f32,
    /// The height laid out.
    pub height: f32,
    /// The header's height; the compact top bar has the same.
    pub header: f32,
    /// The sessions.
    pub sessions: Sessions,
    /// The usage rail.
    pub rail: Rail,
    /// The handles to draw (none below wide).
    pub handles: [Option<Handle>; 2],
    /// The chat panel's width, between the side panels (rules included).
    pub conversation: f32,
    /// The conversation's side padding.
    pub pad: f32,
    /// The reading column: at most 760, centred.
    pub column: f32,
    /// The column with no cap ("Resizable": the chat fills the space between its panels).
    pub full_column: f32,
    /// The width the design decides the gutter and the toolbar on: the column less the
    /// side panels' 1 px rules, at most 760.
    pub measure: f32,
    /// Body text size.
    pub body: f32,
    /// Body line height.
    pub line: f32,
    /// The session title's size.
    pub title: f32,
    /// The composer's width.
    pub composer: f32,
    /// The composer's toolbar.
    pub toolbar: Toolbar,
}

/// The sessions column's design width at `width`: clamp(232, 12vw + 94, 288).
pub fn sessions_default(width: f32) -> f32 {
    clamp_vw(232.0, 12.0, 94.0, 288.0, width).round()
}

/// The rail's design width at `width`: clamp(280, 10vw + 176, 360).
pub fn rail_default(width: f32) -> f32 {
    clamp_vw(280.0, 10.0, 176.0, 360.0, width).round()
}

impl ChatLayout {
    /// The layout of a `viewport` window with the side panels at `sizes`.
    pub fn at(viewport: Viewport, sizes: PanelSizes) -> Self {
        let (w, h) = viewport.logical();
        let class = Class::of(w);
        let short = is_short(h);
        let wide_plus = class == Class::WidePlus;
        let resizes = matches!(class, Class::Wide | Class::WidePlus);

        let mut handles = [None, None];
        let (sessions, rail) = if resizes {
            let sessions_folded = !wide_plus || sizes.sessions.folded;
            let left_least = if sessions_folded { ICON_COLUMN } else { SESSIONS.min };
            let rail_max = RAIL.max_now(w - CHAT_MIN - left_least);
            let rail_width = RAIL.shown(sizes.rail, rail_default(w), rail_max);
            let rail_room = if sizes.rail.folded { 0.0 } else { rail_width };
            let sessions_max = SESSIONS.max_now(w - CHAT_MIN - rail_room);
            let sessions_width = SESSIONS.shown(sizes.sessions, sessions_default(w), sessions_max);
            let rail = if sizes.rail.folded { Rail::Folded } else { Rail::Column(rail_width) };
            handles[1] = Some(Handle { panel: Panel::Rail, x: w - rail_room, split: Split { width: rail_width, folded: sizes.rail.folded }, max: rail_max });
            let sessions = if sessions_folded { Sessions::Icons } else { Sessions::Column(sessions_width) };
            if wide_plus {
                let x = if sizes.sessions.folded { ICON_COLUMN } else { sessions_width };
                handles[0] = Some(Handle { panel: Panel::Sessions, x, split: Split { width: sessions_width, folded: sizes.sessions.folded }, max: sessions_max });
            }
            (sessions, rail)
        } else if class == Class::Medium {
            (Sessions::Drawer(320.0), Rail::Strip)
        } else {
            (Sessions::Drawer((w - 48.0).min(360.0)), Rail::Sheet)
        };

        Self::with_panels(class, short, w, h, sessions, rail, handles)
    }

    /// The layout with the side slot open, `wanted` px wide (the person's last width, or
    /// [`SIDE_DEFAULT`]). At wide and wide+ the slot takes the rail's place and the sessions
    /// fold to the icon column; it keeps between [`SIDE`]'s min and [`SIDE_SHARE`] of the
    /// window, and leaves the chat [`CHAT_MIN`]. Below wide nothing changes here: the slot is
    /// a sheet over the window.
    pub fn with_side(self, wanted: f32) -> Self {
        if self.class < Class::Wide {
            return self;
        }
        let w = self.width;
        let room = (w * SIDE_SHARE).min(w - ICON_COLUMN - CHAT_MIN);
        let width = wanted.clamp(SIDE.min, SIDE.max).min(room).max(SIDE.min.min(room)).round();
        Self::with_panels(self.class, self.short, w, self.height, Sessions::Icons, Rail::Side(width), [None, None])
    }

    /// The numbers that follow from where the side panels are.
    fn with_panels(class: Class, short: bool, w: f32, h: f32, sessions: Sessions, rail: Rail, handles: [Option<Handle>; 2]) -> Self {
        let left = match sessions {
            Sessions::Column(width) => width,
            Sessions::Icons => ICON_COLUMN,
            Sessions::Drawer(_) => 0.0,
        };
        let right = match rail {
            Rail::Column(width) | Rail::Side(width) => width,
            Rail::Strip => USAGE_STRIP,
            Rail::Folded | Rail::Sheet => 0.0,
        };
        let conversation = w - left - right;
        let pad = clamp_vw(16.0, 3.0, 4.0, 56.0, w).round();
        let full_column = conversation - 2.0 * pad;
        let column = full_column.min(READING_MAX);
        // The design decides on the width less the side panels' 1 px rules.
        let rules = f32::from(u8::from(left > 0.0) + u8::from(right > 0.0));
        let measure = (full_column - rules).min(READING_MAX);
        let compact = class == Class::Compact;
        let toolbar = match if compact { w - 24.0 } else { measure } {
            _ if compact => Toolbar::Menu,
            cw if cw >= 720.0 => Toolbar::Full,
            cw if cw >= 600.0 => Toolbar::Inline,
            cw if cw >= 440.0 => Toolbar::Wrap,
            _ => Toolbar::Modes,
        };
        Self {
            class,
            short,
            width: w,
            height: h,
            header: header_height(class, short),
            sessions,
            rail,
            handles,
            conversation,
            pad,
            column,
            full_column,
            measure,
            body: if w < 520.0 { 15.0 } else { 16.0 },
            line: if w < 520.0 { 24.0 } else { 26.0 },
            title: if short { 22.0 } else { clamp_vw(28.0, 2.2, 12.0, 40.0, w).round() },
            composer: if compact { w - 24.0 } else { column },
            toolbar,
        }
    }

    /// Compact: one column, the top bar with the Sessions and Usage buttons.
    pub fn compact(&self) -> bool {
        self.class == Class::Compact
    }

    /// The speaker sits in a 120 px gutter beside the turn (else stacked above it).
    pub fn gutter(&self) -> bool {
        self.measure >= GUTTER_FROM
    }

    /// The welcome title's size: clamp(36, 4vw + 18, 48), 30 when short.
    pub fn welcome_title(&self) -> f32 {
        if self.short {
            30.0
        } else {
            clamp_vw(36.0, 4.0, 18.0, 48.0, self.width).round()
        }
    }

    /// The usage sheet's tallest: 86 % of the window.
    pub fn sheet_max_height(&self) -> f32 {
        self.height * 0.86
    }

    /// The usage sheet's mini waffles: 40 px, as in the design.
    pub fn sheet_waffle(&self) -> f32 {
        40.0
    }

    /// The rail overlay's waffles (medium): 44 px, as in the design.
    pub fn overlay_waffle(&self) -> f32 {
        44.0
    }

    /// How far the model popover's right edge sits from the window's right edge: 60 px in from
    /// the composer's right edge, as the design places it.
    pub fn model_popover_right(&self) -> f32 {
        let left = match self.sessions {
            Sessions::Column(width) => width,
            Sessions::Icons => ICON_COLUMN,
            Sessions::Drawer(_) => 0.0,
        };
        let right_panels = (self.width - left - self.conversation).max(0.0);
        right_panels + (self.conversation - self.column) / 2.0 + 60.0
    }

    /// The rail's waffle size: 36 when short, else 48.
    pub fn rail_waffle(&self) -> f32 {
        if self.short {
            36.0
        } else {
            48.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(w: f32, h: f32) -> ChatLayout {
        ChatLayout::at(Viewport::new(w, h), PanelSizes::default())
    }

    /// (width, height, class, sessions, rail, pad, column, gutter, toolbar, title) at each
    /// "Edge" frame, read from ChatFluid's rules and checked against the rendered frames
    /// (at 1280 the sessions rule sits at x 247 and the rail's at 976: the panels' widths
    /// include their rules).
    #[test]
    #[allow(clippy::type_complexity)]
    fn every_edge_frame_lays_out_as_the_design() {
        use Class::*;
        let cases: [(f32, f32, Class, Sessions, Rail, f32, f32, bool, Toolbar, f32); 10] = [
            (320.0, 640.0, Compact, Sessions::Drawer(272.0), Rail::Sheet, 16.0, 288.0, false, Toolbar::Menu, 28.0),
            (519.0, 760.0, Compact, Sessions::Drawer(360.0), Rail::Sheet, 20.0, 479.0, false, Toolbar::Menu, 28.0),
            (520.0, 760.0, Medium, Sessions::Drawer(320.0), Rail::Strip, 20.0, 424.0, false, Toolbar::Modes, 28.0),
            (899.0, 800.0, Medium, Sessions::Drawer(320.0), Rail::Strip, 31.0, 760.0, true, Toolbar::Full, 32.0),
            (900.0, 800.0, Wide, Sessions::Icons, Rail::Column(280.0), 31.0, 510.0, false, Toolbar::Wrap, 32.0),
            (1279.0, 800.0, Wide, Sessions::Icons, Rail::Column(304.0), 42.0, 760.0, true, Toolbar::Full, 40.0),
            (1280.0, 800.0, WidePlus, Sessions::Column(248.0), Rail::Column(304.0), 42.0, 644.0, true, Toolbar::Inline, 40.0),
            (1920.0, 1080.0, WidePlus, Sessions::Column(288.0), Rail::Column(360.0), 56.0, 760.0, true, Toolbar::Full, 40.0),
            (720.0, 480.0, Medium, Sessions::Drawer(320.0), Rail::Strip, 26.0, 612.0, false, Toolbar::Inline, 22.0),
            (400.0, 1000.0, Compact, Sessions::Drawer(352.0), Rail::Sheet, 16.0, 368.0, false, Toolbar::Menu, 28.0),
        ];
        for (w, h, class, sessions, rail, pad, column, gutter, toolbar, title) in cases {
            let l = at(w, h);
            assert_eq!((l.class, l.sessions, l.rail), (class, sessions, rail), "{w}×{h} panels");
            assert_eq!((l.pad, l.column, l.gutter(), l.toolbar, l.title), (pad, column, gutter, toolbar, title), "{w}×{h} conversation");
        }
    }

    #[test]
    fn the_model_popover_sits_60_in_from_the_composer() {
        // 1024 wide: icons 48, rail 280 (the right panels) and a 696 panel under the 760 cap.
        let l = at(1024.0, 800.0);
        let composer_right_from_window = l.width - match l.sessions { Sessions::Column(w) => w, _ => ICON_COLUMN } - l.conversation;
        assert!((l.model_popover_right() - (composer_right_from_window + (l.conversation - l.column) / 2.0 + 60.0)).abs() < 0.01);
        assert!(l.model_popover_right() > 60.0);
    }

    #[test]
    fn short_and_type_rules() {
        let short = at(720.0, 480.0);
        assert!(short.short);
        assert_eq!((short.header, short.title, short.welcome_title()), (40.0, 22.0, 30.0));
        let compact = at(360.0, 760.0);
        assert_eq!((compact.header, compact.body, compact.line, compact.composer), (44.0, 15.0, 24.0, 336.0));
        let wide = at(1440.0, 900.0);
        assert_eq!((wide.header, wide.body, wide.line, wide.welcome_title()), (48.0, 16.0, 26.0, 48.0));
        assert_eq!(at(1024.0, 800.0).welcome_title(), 48.0);
        assert_eq!(at(360.0, 760.0).welcome_title(), 36.0);
    }

    #[test]
    fn the_conversation_takes_what_the_panels_leave() {
        let l = at(1440.0, 900.0);
        assert_eq!((l.sessions, l.rail), (Sessions::Column(267.0), Rail::Column(320.0)));
        assert_eq!(l.conversation, 1440.0 - 267.0 - 320.0);
        assert_eq!(l.full_column, l.conversation - 2.0 * l.pad);
        assert_eq!(at(1024.0, 800.0).conversation, 1024.0 - 48.0 - 280.0);
        assert_eq!(at(720.0, 800.0).conversation, 720.0 - 56.0);
        assert_eq!(at(360.0, 760.0).conversation, 360.0);
    }

    #[test]
    fn handles_sit_on_the_panel_edges_only_from_wide() {
        for w in [320.0, 519.0, 520.0, 899.0] {
            assert_eq!(at(w, 800.0).handles, [None, None], "{w}");
        }
        let wide = at(1024.0, 800.0);
        assert!(wide.handles[0].is_none(), "wide shows the icon column, not a resizable one");
        let rail = wide.handles[1].expect("the rail resizes at wide");
        assert_eq!((rail.panel, rail.x, rail.split.width), (Panel::Rail, 1024.0 - 280.0, 280.0));
        let plus = at(1440.0, 900.0);
        let sessions = plus.handles[0].expect("the sessions column resizes at wide+");
        assert_eq!((sessions.x, sessions.max), (267.0, 420.0));
        assert_eq!(plus.handles[1].map(|h| (h.x, h.max)), Some((1120.0, 520.0)));
    }

    #[test]
    fn remembered_widths_show_inside_the_room_and_keep_the_chat_at_400() {
        let sizes = PanelSizes { sessions: Stored { width: Some(420.0), folded: false }, rail: Stored { width: Some(520.0), folded: false } };
        let l = ChatLayout::at(Viewport::new(1280.0, 800.0), sizes);
        // The rail may take 1280 − 400 − 200 = 680, so all 520; the sessions then 360.
        assert_eq!((l.sessions, l.rail), (Sessions::Column(360.0), Rail::Column(520.0)));
        assert_eq!(l.conversation, CHAT_MIN);
        let wider = ChatLayout::at(Viewport::new(1920.0, 1080.0), sizes);
        assert_eq!((wider.sessions, wider.rail), (Sessions::Column(420.0), Rail::Column(520.0)), "a wider window gets them back");
        let wide = ChatLayout::at(Viewport::new(900.0, 800.0), sizes);
        assert_eq!(wide.rail, Rail::Column(452.0), "900 − 400 − the 48 px icon column");
        assert!(wide.conversation >= CHAT_MIN);
    }

    #[test]
    fn folded_panels_give_their_room_to_the_chat() {
        let folded = Stored { width: Some(300.0), folded: true };
        let l = ChatLayout::at(Viewport::new(1440.0, 900.0), PanelSizes { sessions: folded, rail: folded });
        assert_eq!((l.sessions, l.rail), (Sessions::Icons, Rail::Folded));
        assert_eq!(l.conversation, 1440.0 - ICON_COLUMN);
        let handles = l.handles.map(|h| h.map(|h| (h.x, h.split.folded)));
        assert_eq!(handles, [Some((ICON_COLUMN, true)), Some((1440.0, true))]);
        let sessions_only = ChatLayout::at(Viewport::new(1280.0, 800.0), PanelSizes { rail: folded, ..PanelSizes::default() });
        assert_eq!(sessions_only.handles[0].map(|h| h.max), Some(420.0), "a folded rail leaves the sessions all their max");
    }

    #[test]
    fn zoom_lays_out_at_the_zoomed_size() {
        // 200 %: a 1024 × 800 window is 512 × 400, compact and short; 1440 × 900 is medium and short.
        let small = ChatLayout::at(Viewport { width: 1024.0, height: 800.0, zoom: 2.0 }, PanelSizes::default());
        assert_eq!((small.class, small.short, small.width), (Class::Compact, true, 512.0));
        let big = ChatLayout::at(Viewport { width: 1440.0, height: 900.0, zoom: 2.0 }, PanelSizes::default());
        assert_eq!((big.class, big.short), (Class::Medium, true));
        assert_eq!(Viewport { width: 800.0, height: 600.0, zoom: 0.0 }.logical(), (800.0, 600.0));
    }

    #[test]
    fn the_side_slot_takes_the_rails_place_and_folds_the_sessions() {
        let l = at(1440.0, 900.0).with_side(SIDE_DEFAULT);
        assert_eq!((l.sessions, l.rail, l.handles), (Sessions::Icons, Rail::Side(620.0), [None, None]));
        assert_eq!(l.conversation, 1440.0 - ICON_COLUMN - 620.0);
        assert!(l.conversation >= CHAT_MIN);
        // Never past 60 % of the window, never under 420, and the chat keeps 400.
        assert_eq!(at(1920.0, 1080.0).with_side(1500.0).rail, Rail::Side(1152.0));
        assert_eq!(at(1440.0, 900.0).with_side(100.0).rail, Rail::Side(420.0));
        let narrow = at(900.0, 800.0).with_side(SIDE_DEFAULT);
        assert_eq!(narrow.rail, Rail::Side(452.0), "900 − 48 − 400");
        assert_eq!(narrow.conversation, CHAT_MIN);
        // Below wide the slot is a sheet: the layout is the one without it.
        assert_eq!(at(720.0, 800.0).with_side(SIDE_DEFAULT), at(720.0, 800.0));
    }

    #[test]
    fn panel_sizes_update_one_panel() {
        let stored = Stored { width: Some(333.0), folded: false };
        let sizes = PanelSizes::default().with(Panel::Rail, stored);
        assert_eq!((sizes.of(Panel::Rail), sizes.of(Panel::Sessions)), (stored, Stored::default()));
        assert_eq!(Panel::Sessions.limits(), SESSIONS);
        assert_eq!(Panel::Rail.label(), "Usage rail");
    }
}
