//! How often the Branch block asks whether the repository moved: quickly after a change, then
//! less and less while nothing happens.

use std::time::Duration;

/// The first wait, and the wait after a change.
pub const FASTEST: Duration = Duration::from_secs(1);
/// The longest wait.
pub const SLOWEST: Duration = Duration::from_secs(8);
/// Every this many quiet polls, git is asked anyway: an edit to a tracked file moves no mtime
/// that is read, and the block's counts must not stay wrong for long.
pub const FULL_EVERY: u32 = 6;

/// The wait after `quiet` polls that found nothing new: doubling from [`FASTEST`] up to [`SLOWEST`].
pub fn delay(quiet: u32) -> Duration {
    FASTEST.saturating_mul(1u32 << quiet.min(3)).min(SLOWEST)
}

/// Should this poll run git, though the signature is the same?
pub fn full_read_due(quiet: u32) -> bool {
    quiet > 0 && quiet.is_multiple_of(FULL_EVERY)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wait_doubles_and_stops_at_eight_seconds() {
        let waits: Vec<u64> = (0..6).map(|quiet| delay(quiet).as_secs()).collect();
        assert_eq!(waits, vec![1, 2, 4, 8, 8, 8]);
        assert_eq!(delay(u32::MAX), SLOWEST);
    }

    #[test]
    fn a_full_read_comes_every_sixth_quiet_poll() {
        assert!(!full_read_due(0));
        assert!(!full_read_due(5));
        assert!(full_read_due(6));
        assert!(full_read_due(12));
    }
}
