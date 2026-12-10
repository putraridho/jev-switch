//! The layout classes and fluid sizes every page shares ("Fluid rules"): a class switches the
//! layout; inside a class a size moves linearly with the window's width, between two limits
//! (the web's `clamp(min, a·vw + b, max)`). Pure.

/// The layout classes, by the window's width.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Class {
    /// Under 520 px: one column, cards and lists.
    Compact,
    /// 520–899 px.
    Medium,
    /// 900–1279 px.
    Wide,
    /// 1280 px and up.
    WidePlus,
}

impl Class {
    /// The class of a window `width` px wide.
    pub fn of(width: f32) -> Self {
        if width < 520.0 {
            Self::Compact
        } else if width < 900.0 {
            Self::Medium
        } else if width < 1280.0 {
            Self::Wide
        } else {
            Self::WidePlus
        }
    }
}

/// `clamp(min, vw% of width + offset, max)`: a size that follows the width between limits.
pub fn clamp_vw(min: f32, vw: f32, offset: f32, max: f32, width: f32) -> f32 {
    (width * vw / 100.0 + offset).clamp(min, max)
}

/// The page's side padding, which the header shares: 16 at 583 px and under, 48 at 1024, 72
/// from 1362, on whole pixels as the design draws it (39 at 899, 66 at 1280).
pub fn page_padding(width: f32) -> f32 {
    clamp_vw(16.0, 7.2, -26.0, 72.0, width).round()
}

/// The widest the content gets (1440 with its padding); wider windows centre it.
pub const CONTENT_MAX: f32 = 1296.0;

/// The distance from the window's side to the content: the page's padding, or more once the
/// content is capped and centred (312 at 1920). The header aligns to the same edges.
pub fn content_edge(width: f32) -> f32 {
    page_padding(width).max((width - CONTENT_MAX) / 2.0)
}

/// A short window (560 px tall or less) tightens its vertical rhythm.
pub fn is_short(height: f32) -> bool {
    height <= 560.0
}

/// The header's height: 40 when short, else 44 compact and 48 from medium up.
pub fn header_height(class: Class, short: bool) -> f32 {
    match (short, class) {
        (true, _) => 40.0,
        (false, Class::Compact) => 44.0,
        (false, _) => 48.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classes_switch_at_the_design_edges() {
        let classes: Vec<Class> = [320.0, 519.0, 520.0, 899.0, 900.0, 1279.0, 1280.0, 1920.0].map(Class::of).into();
        use Class::*;
        assert_eq!(classes, [Compact, Compact, Medium, Medium, Wide, Wide, WidePlus, WidePlus]);
    }

    #[test]
    fn wide_windows_centre_the_content() {
        assert_eq!([content_edge(1024.0), content_edge(1440.0), content_edge(1920.0)], [48.0, 72.0, 312.0]);
    }

    #[test]
    fn the_padding_follows_the_rules_table() {
        let at = page_padding;
        assert_eq!([at(320.0), at(583.0), at(720.0), at(899.0), at(1024.0), at(1280.0), at(1440.0)], [16.0, 16.0, 26.0, 39.0, 48.0, 66.0, 72.0]);
    }
}
