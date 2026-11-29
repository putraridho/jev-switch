//! The in-progress status line: the working mark, the loop meter and how long.

use std::time::Duration;

use crate::render::look::{dots, Look, Role};
use crate::render::motion::Motion;
use crate::render::style::Style;
use crate::render::text::one_line;
use crate::render::width::{display_width, truncate_to_width};

/// Braille spinner frames.
pub const SPINNER_FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

/// The one frame shown in place of the spinner when motion is reduced (`JEV_REDUCED_MOTION`).
pub const STILL_FRAME: &str = "•";

/// How long each spinner frame shows.
pub const SPINNER_FRAME_MS: u128 = 100;

#[derive(Debug, Clone, Default)]
pub struct Spinner {
    frame: usize,
}

impl Spinner {
    pub fn new() -> Self {
        Self::default()
    }

    /// The next frame, wrapping.
    pub fn tick(&mut self) -> &'static str {
        let f = SPINNER_FRAMES[self.frame % SPINNER_FRAMES.len()];
        self.frame = (self.frame + 1) % SPINNER_FRAMES.len();
        f
    }

    /// The frame for a moment in time, so a status line is a pure function of the
    /// elapsed time and needs no spinner state.
    pub fn frame_for(elapsed: Duration) -> &'static str {
        if crate::tty::accessibility::reduced_motion() {
            return STILL_FRAME;
        }
        SPINNER_FRAMES[(elapsed.as_millis() / SPINNER_FRAME_MS) as usize % SPINNER_FRAMES.len()]
    }
}

/// The working meter's dots: `●●●○○`.
pub const WORKING_DOTS: usize = 5;

/// The working meter in place of a spinner: five dots that fill in a loop, ink on the empty
/// colour; a steady meter when the screen keeps still ([`Motion`]).
pub fn working_meter(elapsed: Duration, lk: &Look) -> String {
    let filled = Motion::for_style(lk.style).loop_fill(elapsed, WORKING_DOTS);
    dots(filled, WORKING_DOTS, Role::Ink, lk)
}

/// How long a turn has run: `12s`, `1m 12s`.
pub fn working_time(elapsed: Duration) -> String {
    let secs = elapsed.as_secs();
    if secs >= 60 {
        format!("{}m {:02}s", secs / 60, secs % 60)
    } else {
        format!("{secs}s")
    }
}

/// The in-progress line: `● codex · gpt-6-luna  ●●●○○  12s  shell cargo test`. The working
/// mark and who is working in ink, the meter (which follows `elapsed`), how long in faint, and
/// the activity (the last tool call, optional) in secondary. Cut to at most `width` columns
/// (wide characters counted as 2) with an ellipsis. The caller prints it after [`clear_line`].
pub fn status_line(model_label: &str, elapsed: Duration, activity: Option<&str>, width: usize, style: Style) -> String {
    let lk = Look::new(style);
    let model = one_line(model_label);
    let mut line = lk.ink("●");
    if !model.is_empty() {
        line.push(' ');
        line.push_str(&lk.strong(&model));
    }
    line.push_str(&format!("  {}  {}", working_meter(elapsed, &lk), lk.faint(&working_time(elapsed))));
    if let Some(a) = activity.map(one_line).filter(|a| !a.is_empty()) {
        line.push_str(&format!("  {}", lk.secondary(&a)));
    }
    truncate_to_width(&line, width)
}

/// The field under the status line while a turn runs: `› fix the tes▏` while something is
/// typed, and a hint in its place when nothing is, so it is plain that a message can be typed
/// and queued. A long draft keeps its end (where the cursor is); new lines show as `⏎`; waiting
/// messages are counted at the end. At most `width` columns.
pub fn input_row(draft: &str, queued: usize, width: usize, style: Style) -> String {
    let lk = Look::new(style);
    // The draft is plain typed or pasted text: a stray escape must not be cut in half.
    let draft = crate::render::clean(draft);
    let draft: &str = &draft;
    let prefix = format!("{} ", lk.ink("›"));
    let count = if queued > 0 { format!("  {}", lk.faint(&format!("{queued} queued"))) } else { String::new() };
    let body = if draft.is_empty() {
        let hint = if queued > 0 { "Enter queues another · Esc stops the turn" } else { "type to queue the next message · Esc stops the turn" };
        format!("▏{}", lk.faint(hint))
    } else {
        let flat: String = draft.chars().map(|c| if c == '\n' { '⏎' } else { c }).collect();
        // Room for what is typed: the row, less the prefix, the cursor mark and the count.
        let room = width.saturating_sub(2 + 1 + display_width(&count));
        let room = if display_width(&flat) > room { room.saturating_sub(1) } else { room };
        let mut kept: Vec<char> = Vec::new();
        let mut used = 0;
        for c in flat.chars().rev() {
            let w = crate::render::width::char_width(c);
            if used + w > room {
                break;
            }
            used += w;
            kept.push(c);
        }
        kept.reverse();
        let shown: String = kept.into_iter().collect();
        let cut = if shown.chars().count() < flat.chars().count() { "…" } else { "" };
        format!("{cut}{shown}▏")
    };
    truncate_to_width(&format!("{prefix}{body}{count}"), width)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_field_shows_a_hint_then_the_draft_keeps_its_end_and_counts_the_queue() {
        let empty = input_row("", 0, 80, OFF);
        assert_eq!(empty, "› ▏type to queue the next message · Esc stops the turn");
        assert_eq!(input_row("", 2, 80, OFF), "› ▏Enter queues another · Esc stops the turn  2 queued");
        assert_eq!(input_row("fix it", 0, 40, OFF), "› fix it▏");
        assert_eq!(input_row("a\nb", 1, 40, OFF), "› a⏎b▏  1 queued");
        let long = input_row("the beginning is cut and the end stays", 0, 20, OFF);
        assert!(long.ends_with("end stays▏") && long.contains('…') && display_width(&long) <= 20, "{long}");
        for w in 0..70 {
            for draft in ["", "x", "日本語のとても長いメッセージ", "a\nb\nc"] {
                for queued in [0, 3] {
                    let row = input_row(draft, queued, w, OFF);
                    assert!(display_width(&row) <= w && !row.contains('\n'), "{row:?} at {w}");
                }
            }
        }
    }

    use super::*;
    use crate::render::display_width;
    use crate::render::test_facts::*;

    #[test]
    fn status_line_layout() {
        let s = status_line("codex · gpt-6-luna", Duration::from_secs(12), Some("shell cargo test"), 80, OFF);
        assert_eq!(s, "● codex · gpt-6-luna  ●●●○○  12s  shell cargo test");
        assert_eq!(status_line("codex", Duration::from_millis(300), None, 80, OFF), "● codex  ●●●○○  0s");
        assert_eq!(status_line("codex", Duration::from_secs(125), Some("  "), 80, OFF), "● codex  ●●●○○  2m 05s");
        assert_eq!(status_line("", Duration::from_secs(1), None, 80, OFF), "●  ●●●○○  1s");
        let styled = status_line("codex", Duration::ZERO, Some("a"), 80, ON);
        assert_eq!(crate::render::strip_ansi(&styled), "● codex  ●●●●●  0s  a");
        assert!(styled.contains("\x1b[1m") && styled.contains("codex"), "who is working is strong: {styled:?}");
    }

    #[test]
    fn the_meter_fills_in_a_loop_in_ink_on_the_empty_colour() {
        let lk = Look::with(ON, crate::render::ColorDepth::TrueColor, crate::render::look::DARK);
        let ink = format!("38;2;{};{};{}", 0xF2, 0xEF, 0xE8);
        if Motion::for_style(ON).is_still() {
            return; // reduced motion is on in this environment: covered by motion's own tests
        }
        assert_eq!(crate::render::strip_ansi(&working_meter(Duration::ZERO, &lk)), "●●●●●");
        assert!(working_meter(Duration::ZERO, &lk).contains(&ink));
        assert_ne!(working_meter(Duration::ZERO, &lk), working_meter(crate::render::motion::LOOP_STEP * 2, &lk), "the meter moves");
        assert_eq!(working_meter(Duration::ZERO, &lk), working_meter(crate::render::motion::LOOP_STEP * WORKING_DOTS as u32, &lk), "the loop starts again");
    }

    #[test]
    fn working_time_reads_seconds_then_minutes() {
        assert_eq!(working_time(Duration::from_millis(900)), "0s");
        assert_eq!(working_time(Duration::from_secs(59)), "59s");
        assert_eq!(working_time(Duration::from_secs(72)), "1m 12s");
        assert_eq!(working_time(Duration::from_secs(3605)), "60m 05s");
    }

    #[test]
    fn status_line_fits_every_width() {
        let cases = [
            ("codex · gpt-6-luna", Some("shell cargo test --all-targets -- --nocapture")),
            ("claude · opus", Some("Edit 日本語のファイル名/とても長い/パス.rs")),
            ("grok", Some("🚀🚀🚀 thinking 🚀🚀🚀")),
            ("日本語モデル", None),
        ];
        for (label, activity) in cases {
            for w in 0..60 {
                for style in [ON, OFF] {
                    let s = status_line(label, Duration::from_secs(7), activity, w, style);
                    assert!(display_width(&s) <= w, "{s:?} at {w}");
                    if !style.enabled {
                        no_esc(&s);
                    }
                }
            }
        }
        let s = status_line("codex", Duration::from_secs(1), Some("a very long activity description"), 20, OFF);
        assert!(s.ends_with('…'));
        assert_eq!(display_width(&s), 20);
        // a newline in the activity cannot break the single line
        assert!(!status_line("x", Duration::ZERO, Some("a\nb"), 80, OFF).contains('\n'));
    }

    #[test]
    fn spinner_frames_cycle() {
        let mut sp = Spinner::new();
        let first: Vec<&str> = (0..10).map(|_| sp.tick()).collect();
        assert_eq!(first, SPINNER_FRAMES.to_vec());
        assert_eq!(sp.tick(), SPINNER_FRAMES[0]);
        assert_eq!(Spinner::frame_for(Duration::ZERO), "⠋");
        assert_eq!(Spinner::frame_for(Duration::from_millis(250)), "⠹");
        assert_eq!(Spinner::frame_for(Duration::from_millis(1000)), "⠋");
        assert!(SPINNER_FRAMES.iter().all(|f| display_width(f) == 1));
    }
}
