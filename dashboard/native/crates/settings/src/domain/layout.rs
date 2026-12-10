//! Settings' layout per width ("FLUID" in the design): compact under 520 is an index that
//! drills into pages; medium has a page picker; wide adds the left nav; wide+ also shows a
//! workspace item's details beside its list.

use waffle::fluid::{is_short, Class};

/// The nav's width.
pub const NAV_WIDTH: f32 = 232.0;
/// Between the nav and the page.
pub const NAV_GAP: f32 = 40.0;
/// The widest a page's column gets.
pub const CONTENT_MAX: f32 = 760.0;

/// The sizes of one window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// The window's width.
    pub width: f32,
    /// Its class.
    pub class: Class,
    /// The side padding.
    pub pad: f32,
    /// The left nav shows (wide and up).
    pub nav: bool,
    /// The room beside the nav (or the whole width without it).
    pub room: f32,
    /// The width of the details panel beside a workspace list (wide+ only; 0 otherwise).
    pub detail: f32,
    /// 560 px tall or less.
    pub short: bool,
}

impl Layout {
    /// The layout of a window `width` × `height`.
    pub fn at(width: f32, height: f32) -> Self {
        let class = Class::of(width);
        let pad = match class {
            Class::Compact if width < 360.0 => 10.0,
            Class::Compact => 12.0,
            Class::Medium => 24.0,
            Class::Wide | Class::WidePlus => 32.0,
        };
        let nav = matches!(class, Class::Wide | Class::WidePlus);
        let room = if nav { width - 2.0 * pad - NAV_WIDTH - NAV_GAP } else { width - 2.0 * pad };
        let detail = if class == Class::WidePlus { (room * 0.38).clamp(340.0, 420.0).round() } else { 0.0 };
        Self { width, class, pad, nav, room, detail, short: is_short(height) }
    }

    /// Under 520 px.
    pub fn compact(&self) -> bool {
        self.class == Class::Compact
    }

    /// 520–899 px.
    pub fn medium(&self) -> bool {
        self.class == Class::Medium
    }

    /// The page title's size.
    pub fn title(&self) -> f32 {
        match self.class {
            _ if self.compact() || self.short => 30.0,
            Class::Medium => 34.0,
            _ => 40.0,
        }
    }

    /// Above the page.
    pub fn top(&self) -> f32 {
        if self.compact() {
            4.0
        } else if self.short {
            18.0
        } else {
            28.0
        }
    }

    /// How far the page scrolls before its head is out of sight and the condensed head
    /// sticks at the top: the space above, the title, the line under it and the gap below.
    pub fn head_scrolled(&self) -> f32 {
        self.top() + (self.title() * 1.1).round() + 4.0 + 20.0 + if self.short { 14.0 } else { 20.0 }
    }

    /// The condensed head's height.
    pub const STICKY: f32 = 52.0;

    /// Below the page.
    pub fn bottom(&self) -> f32 {
        if self.compact() {
            28.0
        } else {
            48.0
        }
    }

    /// Between the panels.
    pub fn gap(&self) -> f32 {
        if self.compact() {
            16.0
        } else {
            24.0
        }
    }

    /// A panel's side padding.
    pub fn panel_pad(&self) -> f32 {
        if self.compact() {
            14.0
        } else {
            20.0
        }
    }

    /// The width inside a panel of the page's column.
    pub fn panel_inner(&self) -> f32 {
        if self.compact() {
            self.width - 2.0 * self.pad - 28.0
        } else {
            self.room.min(CONTENT_MAX) - 40.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_class_has_its_frame() {
        let plus = Layout::at(1440.0, 970.0);
        assert!(plus.nav && plus.detail >= 340.0 && plus.title() == 40.0);
        let wide = Layout::at(1024.0, 1001.0);
        assert!(wide.nav && wide.detail == 0.0);
        assert_eq!(wide.room, 1024.0 - 64.0 - NAV_WIDTH - NAV_GAP);
        let medium = Layout::at(720.0, 1053.0);
        assert!(!medium.nav && medium.medium() && medium.title() == 34.0 && medium.pad == 24.0);
        let compact = Layout::at(320.0, 1320.0);
        assert!(compact.compact() && compact.pad == 10.0 && compact.top() == 4.0);
        assert_eq!(Layout::at(720.0, 480.0).title(), 30.0);
        assert_eq!(plus.head_scrolled(), 28.0 + 44.0 + 24.0 + 20.0);
    }
}
