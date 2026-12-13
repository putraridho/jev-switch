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
    /// The Usage page: four dots, one hollow.
    Usage,
    /// Chat: a speech bubble.
    Chat,
    /// Agents: a robot's head.
    Agents,
    /// Settings: a gear.
    Settings,
    /// The sidebar's toggle: a window with its left pane marked.
    Panel,
    /// The app mark's red square (with [`Icon::BrandPaper`] and [`Icon::BrandSalmon`] on top).
    BrandSquare,
    /// The app mark's paper stripes.
    BrandPaper,
    /// The app mark's salmon stripes.
    BrandSalmon,
}

impl Icon {
    const ALL: [(Self, &'static str, &'static [u8]); 20] = [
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
        (Self::Usage, "icons/usage.svg", include_bytes!("../assets/icons/usage.svg")),
        (Self::Chat, "icons/chat.svg", include_bytes!("../assets/icons/chat.svg")),
        (Self::Agents, "icons/agents.svg", include_bytes!("../assets/icons/agents.svg")),
        (Self::Settings, "icons/settings.svg", include_bytes!("../assets/icons/settings.svg")),
        (Self::Panel, "icons/panel.svg", include_bytes!("../assets/icons/panel.svg")),
        (Self::BrandSquare, "icons/brand-square.svg", include_bytes!("../assets/icons/brand-square.svg")),
        (Self::BrandPaper, "icons/brand-paper.svg", include_bytes!("../assets/icons/brand-paper.svg")),
        (Self::BrandSalmon, "icons/brand-salmon.svg", include_bytes!("../assets/icons/brand-salmon.svg")),
    ];

    fn path(self) -> &'static str {
        Self::ALL.iter().find(|(icon, ..)| *icon == self).map_or("", |(_, path, _)| path)
    }

    /// The icon at `size` px in `color`.
    pub fn draw(self, size: f32, color: Hsla) -> Svg {
        svg().path(self.path()).size(px(size)).flex_none().text_color(color)
    }
}

/// The Flashboard app mark at `size` px: the red square of the app icon (`packaging/icons`)
/// crossed by its paper and salmon stripes, in the icon's own colours on either theme.
pub fn app_mark(size: f32) -> gpui::Div {
    let layer = |icon: Icon, color: Hsla| icon.draw(size, color).absolute().top_0().left_0();
    gpui::div()
        .relative()
        .flex_none()
        .size(px(size))
        .child(layer(Icon::BrandSquare, crate::theme::brand::RED))
        .child(layer(Icon::BrandSalmon, crate::theme::brand::SALMON))
        .child(layer(Icon::BrandPaper, crate::theme::brand::PAPER))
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
