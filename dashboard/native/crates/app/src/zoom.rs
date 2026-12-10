//! Zoom (Mod +, Mod −, Mod 0): the steps, the saved setting both the Svelte app and Settings ›
//! Appearance use (`zoom_pct`), and the windows following it.

use std::rc::Rc;

use flashboard_settings::domain::appearance::ZOOMS;
use std::sync::atomic::{AtomicU16, Ordering};

use gpui::{px, App, Window};
use jev_usage_core::ipc::SettingsPatch;

use crate::tray::TrayPorts;

/// GPUI's default rem, in px: what a window's rem size is at 100 %.
const BASE_REM: f32 = 16.0;

/// A zoom forced from the command line (`--zoom 150`), for captures and checks; 0 when none.
static FORCED: AtomicU16 = AtomicU16::new(0);

/// Forces the zoom to `percent` whatever the saved setting says, for this run.
pub fn force(percent: u16) {
    FORCED.store(percent, Ordering::Relaxed);
}

/// The zoom in effect: the forced one, else the saved `saved`.
fn effective(saved: u16) -> u16 {
    match FORCED.load(Ordering::Relaxed) {
        0 => saved,
        forced => forced,
    }
}

/// Makes `percent` the zoom every size is drawn at, and `window`'s rem size follow it.
pub fn adopt(window: &mut Window, saved: u16) {
    let percent = effective(saved);
    waffle::set_zoom(waffle::zoom::factor_of(percent));
    window.set_rem_size(rem(percent));
}

/// A zoom command.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Step {
    /// One step bigger.
    In,
    /// One step smaller.
    Out,
    /// Back to 100 %.
    Reset,
}

/// The zoom after `step` from `current` percent: the next of Settings' five steps (100 to 200),
/// stopping at the ends. A value between steps counts as the step below it.
pub fn next(current: u16, step: Step) -> u16 {
    let at = ZOOMS.iter().rposition(|&z| z <= current).unwrap_or(0);
    match step {
        Step::In => ZOOMS[(at + 1).min(ZOOMS.len() - 1)],
        Step::Out => ZOOMS[at.saturating_sub(1)],
        Step::Reset => ZOOMS[0],
    }
}

/// The words a toast says after a zoom command.
pub fn words(percent: u16) -> String {
    format!("Zoom {percent}%")
}

/// A window's rem size at `percent`.
pub fn rem(percent: u16) -> gpui::Pixels {
    px(BASE_REM * f32::from(percent) / 100.0)
}

/// Runs `step` from the saved zoom: saves the result (every window follows it) and says what it
/// is now.
pub fn apply(cx: &mut App, ports: &TrayPorts, step: Step) -> u16 {
    let now = ports.feed.settings().zoom_pct;
    let target = next(now, step);
    if target != now {
        ports.save(SettingsPatch { zoom_pct: Some(target), ..SettingsPatch::default() }, cx);
    }
    target
}

/// Keeps the zoom factor and every window's rem size at the saved zoom for as long as the app
/// runs, drawing the windows again when it changes (no restart).
pub fn follow(cx: &mut App, ports: Rc<TrayPorts>) {
    cx.spawn(async move |cx| {
        let mut applied: Option<u16> = None;
        loop {
            let percent = effective(ports.feed.settings().zoom_pct);
            let changed = ports.feed.changed();
            if applied != Some(percent) {
                applied = Some(percent);
                cx.update(|cx| {
                    waffle::set_zoom(waffle::zoom::factor_of(percent));
                    for window in cx.windows() {
                        window.update(cx, |_, window, _| window.set_rem_size(rem(percent))).ok();
                    }
                    // Every size is drawn with the new factor: draw every window again.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_walk_the_five_zooms_and_stop_at_the_ends() {
        assert_eq!(next(100, Step::In), 125);
        assert_eq!(next(175, Step::In), 200);
        assert_eq!(next(200, Step::In), 200);
        assert_eq!(next(125, Step::Out), 100);
        assert_eq!(next(100, Step::Out), 100);
        assert_eq!(next(175, Step::Reset), 100);
    }

    #[test]
    fn a_zoom_between_steps_counts_as_the_step_below() {
        assert_eq!(next(130, Step::In), 150);
        assert_eq!(next(130, Step::Out), 100);
    }

    #[test]
    fn a_window_at_200_percent_has_twice_the_rem() {
        assert_eq!(rem(200), px(32.0));
        assert_eq!(words(125), "Zoom 125%");
    }
}
