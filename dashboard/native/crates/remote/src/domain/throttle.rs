//! Slowing down guessing: after too many failed tries in a minute (a wrong token or pairing
//! code), every unproven request is refused until the minute has passed.

use std::collections::VecDeque;

/// The window failures are counted in.
pub const WINDOW_MS: u64 = 60_000;
/// Failures allowed in a window.
pub const LIMIT: usize = 10;

/// The failed tries of the last minute.
#[derive(Clone, Debug, Default)]
pub struct Throttle {
    failures: VecDeque<u64>,
}

impl Throttle {
    /// Whether an unproven request may be tried at `now_ms`.
    pub fn allows(&mut self, now_ms: u64) -> bool {
        while self.failures.front().is_some_and(|at| now_ms.saturating_sub(*at) >= WINDOW_MS) {
            self.failures.pop_front();
        }
        self.failures.len() < LIMIT
    }

    /// Counts a failed try at `now_ms`.
    pub fn failed(&mut self, now_ms: u64) {
        if self.failures.len() < LIMIT {
            self.failures.push_back(now_ms);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_failures_close_it_for_a_minute() {
        let mut throttle = Throttle::default();
        for at in 0..LIMIT as u64 {
            assert!(throttle.allows(at));
            throttle.failed(at);
        }
        assert!(!throttle.allows(100));
        assert!(!throttle.allows(WINDOW_MS - 1));
        assert!(throttle.allows(WINDOW_MS));
    }
}
