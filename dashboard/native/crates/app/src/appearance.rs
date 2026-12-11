//! Settings › Appearance › Theme, applied to every page and window: the pages draw with the
//! theme Settings chose unless `--theme` or `JEV_THEME` forced one, so choosing Dark changes
//! Usage, Chat and the agents at once, and System follows the desktop again.

use std::rc::Rc;

use flashboard_settings::interface::forced;
use gpui::App;
use jev_usage_core::ipc::Theme;

use crate::tray::TrayPorts;

/// Follows the saved theme for as long as the app runs.
pub fn follow(cx: &mut App, ports: Rc<TrayPorts>) {
    cx.spawn(async move |cx| {
        let mut applied: Option<Theme> = None;
        loop {
            let theme = ports.feed.settings().theme;
            let changed = ports.feed.changed();
            if applied != Some(theme) {
                applied = Some(theme);
                cx.update(|cx| {
                    waffle::theme::choose(forced(theme));
                    cx.refresh_windows();
                });
            }
            if !changed.await {
                return;
            }
        }
    })
    .detach();
}
