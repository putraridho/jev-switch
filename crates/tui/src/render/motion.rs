//! The design's motions as pure functions of elapsed time (see `docs/design/terminal.md`):
//! whole cells only, under a third of a second, only on change. A row inks in (empty → faint →
//! secondary → its own colour), a rule is drawn a group of cells at a time, a review mark blinks
//! twice and a limit mark three times, and the working meter fills in a loop.
//!
//! Every motion has a final state, and a [`Motion`] that is still (reduced motion, or colour
//! off: a pipe, `-p`, `--no-color`, `NO_COLOR`) answers with it at once, so a still screen is
//! the moving one's last frame.

use std::time::Duration;

use crate::render::look::Role;
use crate::render::Style;

/// How long each colour step of an ink-in lasts; the row reaches its own colour after three.
pub const INK_STEP: Duration = Duration::from_millis(40);
/// How long a rule takes to draw across, whatever its length.
pub const RULE_DRAW: Duration = Duration::from_millis(200);
/// A rule is drawn this many cells at a time.
pub const RULE_GROUP: usize = 4;
/// One half of a blink: the mark off, or back on.
pub const BLINK_HALF: Duration = Duration::from_millis(80);
/// The review mark blinks twice when a worker becomes ready to review.
pub const REVIEW_BLINKS: u32 = 2;
/// The limit mark blinks three times when a plan hits its limit.
pub const LIMIT_BLINKS: u32 = 3;
/// How long the loop meter holds each fill.
pub const LOOP_STEP: Duration = Duration::from_millis(200);

/// Whether the screen moves. Cheap to copy; build one per frame with [`Motion::for_style`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Motion {
    still: bool,
}

impl Motion {
    /// The screen keeps still: every motion is at its final state.
    pub const STILL: Motion = Motion { still: true };
    /// The screen moves.
    pub const MOVING: Motion = Motion { still: false };

    /// Still under reduced motion (`JEV_REDUCED_MOTION`, `REDUCE_MOTION`) or with colour off.
    pub fn for_style(style: Style) -> Self {
        Self { still: !style.enabled || crate::tty::accessibility::reduced_motion() }
    }

    pub fn is_still(self) -> bool {
        self.still
    }

    /// The colour of a row that appeared `since` ago and settles on `last`: empty, faint,
    /// secondary, then `last`, one [`INK_STEP`] each. A step never goes brighter than `last`
    /// (a faint row stops at faint).
    pub fn ink_in(self, since: Duration, last: Role) -> Role {
        if self.still {
            return last;
        }
        let step = match since.as_millis() / INK_STEP.as_millis() {
            0 => Role::Empty,
            1 => Role::Faint,
            2 => Role::Secondary,
            _ => return last,
        };
        if brightness(step) >= brightness(last) {
            last
        } else {
            step
        }
    }

    /// How many of a rule's `total` cells are drawn `since` it started: a [`RULE_GROUP`] at a
    /// time, all of them after [`RULE_DRAW`].
    pub fn rule_cells(self, since: Duration, total: usize) -> usize {
        if self.still || since >= RULE_DRAW {
            return total;
        }
        let groups = total.div_ceil(RULE_GROUP);
        let shown = (groups as u128 * since.as_millis()).div_ceil(RULE_DRAW.as_millis()) as usize;
        (shown * RULE_GROUP).min(total)
    }

    /// Whether a mark that started blinking `since` ago shows: off, on, `n` times, then on.
    pub fn blink(self, since: Duration, n: u32) -> bool {
        if self.still {
            return true;
        }
        let half = since.as_millis() / BLINK_HALF.as_millis();
        half >= u128::from(n) * 2 || half % 2 == 1
    }

    /// How many of a loop meter's `total` dots are filled at `elapsed`: one more each
    /// [`LOOP_STEP`], from one to all, then again. Still, a steady meter about half full.
    pub fn loop_fill(self, elapsed: Duration, total: usize) -> usize {
        if total == 0 {
            return 0;
        }
        if self.still {
            return total.div_ceil(2);
        }
        1 + (elapsed.as_millis() / LOOP_STEP.as_millis()) as usize % total
    }
}

/// How far a role stands from the background, for the ink-in order. Every colour that means
/// something (ink, alert, decide, added) is a final colour, as bright as ink.
fn brightness(role: Role) -> u8 {
    match role {
        Role::Empty | Role::Rule => 0,
        Role::Faint => 1,
        Role::Secondary => 2,
        Role::Ink | Role::Alert | Role::Decide | Role::Added => 3,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn a_row_inks_in_through_the_steps_in_about_120ms() {
        let m = Motion::MOVING;
        let steps: Vec<Role> = [0, 39, 40, 80, 119, 120, 5000].iter().map(|t| m.ink_in(ms(*t), Role::Ink)).collect();
        assert_eq!(steps, [Role::Empty, Role::Empty, Role::Faint, Role::Secondary, Role::Secondary, Role::Ink, Role::Ink]);
        assert_eq!(m.ink_in(ms(90), Role::Decide), Role::Secondary);
        assert_eq!(m.ink_in(ms(130), Role::Decide), Role::Decide);
    }

    #[test]
    fn an_ink_in_never_overshoots_a_dim_final_colour() {
        let m = Motion::MOVING;
        assert_eq!(m.ink_in(ms(0), Role::Faint), Role::Empty);
        assert_eq!(m.ink_in(ms(50), Role::Faint), Role::Faint);
        assert_eq!(m.ink_in(ms(90), Role::Faint), Role::Faint);
        assert_eq!(m.ink_in(ms(90), Role::Secondary), Role::Secondary);
    }

    #[test]
    fn a_rule_draws_a_group_of_cells_at_a_time_and_ends_whole() {
        let m = Motion::MOVING;
        assert_eq!(m.rule_cells(ms(0), 30), 0);
        let mut last = 0;
        for t in (0..=200).step_by(10) {
            let n = m.rule_cells(ms(t), 30);
            assert!(n >= last && (n.is_multiple_of(RULE_GROUP) || n == 30), "{n} at {t}ms");
            last = n;
        }
        assert_eq!(m.rule_cells(ms(100), 32), 16);
        assert_eq!(m.rule_cells(RULE_DRAW, 30), 30);
        assert_eq!(m.rule_cells(ms(1), 3), 3, "never more than the rule");
        assert_eq!(m.rule_cells(ms(50), 0), 0);
    }

    #[test]
    fn a_blink_goes_off_and_on_n_times_then_stays_on() {
        let m = Motion::MOVING;
        let seen: Vec<bool> = (0..6).map(|h| m.blink(BLINK_HALF * h, REVIEW_BLINKS)).collect();
        assert_eq!(seen, [false, true, false, true, true, true]);
        assert!(!m.blink(BLINK_HALF * 4, LIMIT_BLINKS) && m.blink(BLINK_HALF * 6, LIMIT_BLINKS));
        assert!(m.blink(ms(0), 0));
        assert!(BLINK_HALF * 2 * REVIEW_BLINKS < ms(340), "the review blink stays under a third of a second");
    }

    #[test]
    fn the_loop_meter_fills_one_dot_a_step_and_starts_again() {
        let m = Motion::MOVING;
        let fills: Vec<usize> = (0..7).map(|s| m.loop_fill(LOOP_STEP * s, 5)).collect();
        assert_eq!(fills, [1, 2, 3, 4, 5, 1, 2]);
        assert_eq!(m.loop_fill(ms(10), 0), 0);
    }

    #[test]
    fn a_still_screen_shows_every_final_state_at_once() {
        let m = Motion::STILL;
        assert!(m.is_still());
        assert_eq!(m.ink_in(ms(0), Role::Ink), Role::Ink);
        assert_eq!(m.ink_in(ms(0), Role::Faint), Role::Faint);
        assert_eq!(m.rule_cells(ms(0), 30), 30);
        assert!(m.blink(ms(0), REVIEW_BLINKS));
        assert_eq!(m.loop_fill(ms(0), 5), 3);
        assert_eq!(m.loop_fill(ms(999), 5), 3, "a still meter does not move");
        assert_eq!(Motion::for_style(Style::off()), Motion::STILL, "no colour, no motion");
    }
}
