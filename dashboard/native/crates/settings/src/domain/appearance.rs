//! The Appearance page's choices: the three themes, the zoom steps and the clocks, in the order
//! the page shows them, and the example time the Clock row reads.

use jev_usage_core::ipc::{HourCycle, Theme};
use jev_usage_core::text::{time_of_day, LocalStamp, LocalTime};
use jev_usage_core::time::UnixSeconds;

/// The theme tiles, in order.
pub const THEMES: [Theme; 3] = [Theme::System, Theme::Light, Theme::Dark];

/// The zoom steps the service accepts, in order.
pub const ZOOMS: [u16; 5] = [100, 125, 150, 175, 200];

/// The zoom segments' labels ("%" only on the first).
pub const ZOOM_LABELS: [&str; 5] = ["100%", "125", "150", "175", "200"];

/// The clock segments, in order.
pub const CLOCKS: [HourCycle; 3] = [HourCycle::Auto, HourCycle::H12, HourCycle::H24];

/// The Theme panel's line: what System follows right now.
pub fn theme_purpose(system_dark: bool) -> String {
    format!("System follows your computer, which is {} right now.", if system_dark { "dark" } else { "light" })
}

/// The position of `value` in `list`, or the first.
pub fn chosen<T: PartialEq>(list: &[T], value: &T) -> usize {
    list.iter().position(|v| v == value).unwrap_or(0)
}

/// 4:30 in the afternoon, wherever it is read.
struct HalfPastFour;

impl LocalTime for HalfPastFour {
    fn local(&self, _: UnixSeconds) -> LocalStamp {
        LocalStamp { year: 2026, month: 1, day: 1, weekday: 3, hour: 16, minute: 30 }
    }
}

/// How a reset at 4:30 PM reads with `hour` ("4:30 PM", "16:30").
pub fn clock_example(hour: HourCycle) -> String {
    time_of_day(UnixSeconds(0), &HalfPastFour, hour)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choices_and_the_example_follow_the_setting() {
        assert_eq!(clock_example(HourCycle::H24), "16:30");
        assert_eq!(clock_example(HourCycle::H12), "4:30 PM");
        assert_eq!(chosen(&ZOOMS, &150), 2);
        assert_eq!(chosen(&THEMES, &Theme::Dark), 2);
        assert_eq!(theme_purpose(false), "System follows your computer, which is light right now.");
    }
}
