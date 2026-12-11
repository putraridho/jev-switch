//! The Waffle icons: 16 px glyphs drawn with a 1.5 px stroke, one SVG each, tinted with the
//! text colour they are given. They are bundled, and served to GPUI by [`Assets`].

use std::borrow::Cow;

use gpui::{prelude::*, svg, AssetSource, Hsla, SharedString, Svg};
use crate::zoom::px;

/// An icon.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Icon {
    /// Refresh.
    Refresh,
    /// A stale reading.
    Clock,
    /// A failure.
    Warn,
    /// Back.
    Back,
    /// A select's chevron.
    Chev,
    /// Go on.
    Arrow,
    /// Copy.
    Copy,
    /// Found, selected.
    Check,
    /// Not set up.
    Dash,
    /// Checking.
    Dots,
    /// The warning mark (a solid triangle pointing left).
    Mark,
    /// The arc of a spinner.
    Spin,
}

impl Icon {
    const ALL: [(Self, &'static str, &'static [u8]); 12] = [
        (Self::Refresh, "icons/refresh.svg", include_bytes!("../assets/icons/refresh.svg")),
        (Self::Clock, "icons/clock.svg", include_bytes!("../assets/icons/clock.svg")),
        (Self::Warn, "icons/warn.svg", include_bytes!("../assets/icons/warn.svg")),
        (Self::Back, "icons/back.svg", include_bytes!("../assets/icons/back.svg")),
        (Self::Chev, "icons/chev.svg", include_bytes!("../assets/icons/chev.svg")),
        (Self::Arrow, "icons/arrow.svg", include_bytes!("../assets/icons/arrow.svg")),
        (Self::Copy, "icons/copy.svg", include_bytes!("../assets/icons/copy.svg")),
        (Self::Check, "icons/check.svg", include_bytes!("../assets/icons/check.svg")),
        (Self::Dash, "icons/dash.svg", include_bytes!("../assets/icons/dash.svg")),
        (Self::Dots, "icons/dots.svg", include_bytes!("../assets/icons/dots.svg")),
        (Self::Mark, "icons/mark.svg", include_bytes!("../assets/icons/mark.svg")),
        (Self::Spin, "icons/spin.svg", include_bytes!("../assets/icons/spin.svg")),
    ];

    fn path(self) -> &'static str {
        Self::ALL.iter().find(|(icon, ..)| *icon == self).map_or("", |(_, path, _)| path)
    }

    /// The icon at `size` px in `color`.
    pub fn draw(self, size: f32, color: Hsla) -> Svg {
        svg().path(self.path()).size(px(size)).flex_none().text_color(color)
    }
}

/// Serves the bundled icons to GPUI (`Application::with_assets`).
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(Icon::ALL.iter().find(|(_, p, _)| *p == path).map(|(.., bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(Icon::ALL.iter().filter(|(_, p, _)| p.starts_with(path)).map(|(_, p, _)| SharedString::from(*p)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_served() {
        for (icon, path, _) in Icon::ALL {
            assert!(Assets.load(icon.path()).ok().flatten().is_some(), "{path}");
        }
        assert_eq!(Assets.list("icons/").map(|l| l.len()).unwrap_or(0), Icon::ALL.len());
    }
}
