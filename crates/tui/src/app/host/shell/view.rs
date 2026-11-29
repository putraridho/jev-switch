//! How a `!command` looks in the transcript: a `$ command ┄┄┄` head, its output in secondary
//! (failure words in alert), and a closing rule with how it ended (`┄┄┄ exit 0 · 0.1s`, or
//! `─── ■ exit 101 · 48s` in alert), then what goes with the next message. A long output names
//! the file it is kept in, the path in ink. Plain text with colour off; every row the code
//! builds is cut to the width (the command's own output lines are left whole, as printed).

use crate::render::grouped;
use super::ShellRun;
use crate::render::look::{rule, Look};
use crate::render::wrap::wrap_to_width;
use crate::render::{display_width, truncate_to_width};

/// The output's indent under the head.
const INDENT: &str = "  ";

/// Words in a command's output that mean it failed, shown in alert.
const FAILURE_WORDS: [&str; 4] = ["FAILED", "FAIL", "ERROR", "PANICKED"];

/// The block's head: `$ git status --short ┄┄┄┄┄┄┄┄`.
pub fn head(command: &str, width: usize, lk: &Look) -> String {
    let shown = truncate_to_width(&format!("$ {command}"), width.saturating_sub(2).max(1));
    let fill = width.saturating_sub(display_width(&shown) + 1);
    let mut row = lk.ink(&shown);
    if fill > 0 {
        row.push(' ');
        row.push_str(&lk.rule_ink(&"┄".repeat(fill)));
    }
    truncate_to_width(&row, width)
}

/// One line of the command's output: indented, secondary, its failure words in alert.
pub fn output_line(line: &str, lk: &Look) -> String {
    // A command's output is untrusted (`ls --color`, a hostile file name): cleaned first.
    let line = crate::render::clean(line);
    let line: &str = &line;
    let mut out = String::from(INDENT);
    let mut plain = String::new();
    for word in split_words(line) {
        if FAILURE_WORDS.contains(&word) {
            out.push_str(&lk.secondary(&std::mem::take(&mut plain)));
            out.push_str(&lk.alert(word));
        } else {
            plain.push_str(word);
        }
    }
    out.push_str(&lk.secondary(&plain));
    out
}

/// `line` cut into runs of letters and digits and the runs between them.
fn split_words(line: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut word = None;
    for (i, c) in line.char_indices() {
        let w = c.is_alphanumeric();
        if word.is_some_and(|was| was != w) {
            parts.push(&line[start..i]);
            start = i;
        }
        word = Some(w);
    }
    if start < line.len() {
        parts.push(&line[start..]);
    }
    parts
}

/// The rows after the output: the closing rule with how it ended, then what goes with the
/// next message.
pub fn end(run: &ShellRun, width: usize, lk: &Look) -> Vec<String> {
    let mut rows = vec![close(run, width, lk)];
    rows.extend(goes_with_next(run, width, lk));
    rows
}

/// The closing rule: `┄┄┄┄┄ exit 0 · 0.1s` (dashed, the exit secondary) on success; a solid
/// rule and `■ exit 101 · 48s` in alert when it failed, `■ stopped · 3.0s` when the person
/// stopped it, `✗ could not start`
/// when it never ran.
pub fn close(run: &ShellRun, width: usize, lk: &Look) -> String {
    let took = took_label(run.took);
    let (status, ok) = match (&run.failed, run.code) {
        (Some(why), _) => (format!("✗ could not start: {why}"), false),
        (None, _) if run.stopped => (format!("■ stopped · {took}"), false),
        (None, Some(0)) => (format!("exit 0 · {took}"), true),
        (None, Some(code)) => (format!("■ exit {code} · {took}"), false),
        (None, None) => (format!("■ stopped by a signal · {took}"), false),
    };
    let status = truncate_to_width(&status, width.saturating_sub(2).max(1));
    let fill = width.saturating_sub(display_width(&status) + 1);
    let row = if ok {
        format!("{} {}", lk.rule_ink(&"┄".repeat(fill)), lk.secondary(&status))
    } else {
        format!("{} {}", lk.alert(&rule(fill)), lk.alert(&status))
    };
    truncate_to_width(&row, width)
}

/// What the next message carries. A short output: one faint row. A long one: `All 5,031 lines
/// are in .jev/outputs/….log` (the path in ink), then what the message carries of it.
pub fn goes_with_next(run: &ShellRun, width: usize, lk: &Look) -> Vec<String> {
    let Some(full) = &run.full else {
        if run.failed.is_some() {
            return Vec::new();
        }
        return vec![truncate_to_width(&lk.faint("the output goes with your next message"), width)];
    };
    let capped = if full.capped { " (cut at 50 MB)" } else { "" };
    let mut rows = vec![truncate_to_width(&format!("{}{}{}", lk.secondary(&format!("All {} lines are in ", grouped(full.lines as u64))), lk.ink(&full.path), lk.faint(capped)), width)];
    let kept = run.output.lines().count();
    let errors = match full.notable_total {
        0 => String::new(),
        1 => ", the 1 line that looks like an error from anywhere in it".to_string(),
        n => format!(", the {} lines that look like errors from anywhere in it", grouped(n as u64)),
    };
    let carries = format!("Your next message carries the last {} lines{errors}, and that file, so the model can read the rest.", grouped(kept as u64));
    rows.extend(wrap_to_width(&carries, width).iter().map(|r| truncate_to_width(&lk.secondary(r), width)));
    rows
}

/// How long it ran: `0.1s` under ten seconds, then `48s`, `2m05s`.
pub fn took_label(took: std::time::Duration) -> String {
    let ms = u64::try_from(took.as_millis()).unwrap_or(u64::MAX);
    if ms < 10_000 {
        format!("{:.1}s", ms as f64 / 1000.0)
    } else {
        jev_shared::domain::wording::human_duration(ms)
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::host::shell::full_output::FullOutput;
    use crate::render::{strip_ansi, ColorDepth, Style};
    use std::time::Duration;

    fn plain() -> Look {
        Look::with(Style::off(), ColorDepth::TrueColor, crate::render::look::DARK)
    }

    fn colour() -> Look {
        Look::with(Style::on(), ColorDepth::TrueColor, crate::render::look::DARK)
    }

    fn run(code: Option<i32>, took_ms: u64) -> ShellRun {
        ShellRun { command: "git status --short".into(), output: " M src/importer.rs".into(), truncated: false, code, failed: None, stopped: false, full: None, took: Duration::from_millis(took_ms) }
    }

    #[test]
    fn a_passing_run_reads_as_a_dashed_block() {
        let lk = plain();
        assert_eq!(head("git status --short", 40, &lk), "$ git status --short ┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄");
        assert_eq!(output_line(" M src/importer.rs", &lk), "   M src/importer.rs");
        assert_eq!(end(&run(Some(0), 120), 40, &lk), ["┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄ exit 0 · 0.1s", "the output goes with your next message"]);
    }

    #[test]
    fn a_failing_run_closes_in_alert_with_its_failure_words() {
        let lk = plain();
        assert_eq!(close(&run(Some(101), 48_000), 30, &lk), "───────────── ■ exit 101 · 48s");
        assert_eq!(close(&run(None, 3_000), 36, &lk), "─────── ■ stopped by a signal · 3.0s");
        let stopped = ShellRun { stopped: true, ..run(None, 3_000) };
        assert_eq!(close(&stopped, 24, &lk), "─────── ■ stopped · 3.0s");
        let never = ShellRun { failed: Some("no such shell".into()), ..run(None, 0) };
        assert_eq!(end(&never, 36, &lk), ["─── ✗ could not start: no such shell"]);

        let lk = colour();
        let alert = lk.alert("x").replace("x\x1b[0m", "");
        let secondary = lk.secondary("x").replace("x\x1b[0m", "");
        let closed = close(&run(Some(101), 48_000), 30, &lk);
        assert!(closed.starts_with(&alert) && !closed.contains(&secondary), "{closed:?}");
        let ok = close(&run(Some(0), 100), 30, &lk);
        assert!(!ok.contains(&alert) && ok.contains(&secondary), "{ok:?}");
        let line = output_line("test result: FAILED. 213 passed; 1 failed", &lk);
        assert!(line.contains(&lk.alert("FAILED")), "{line:?}");
        assert!(!line.contains(&lk.alert("failed")), "only the shouted word: {line:?}");
        assert_eq!(strip_ansi(&line), "  test result: FAILED. 213 passed; 1 failed");
    }

    #[test]
    fn a_long_output_names_its_file_with_the_path_in_ink() {
        let full = FullOutput { path: ".jev/outputs/1795952-cargo-test-workspace.log".into(), lines: 5031, bytes: 1, capped: false, notable: vec!["e".into(); 3], notable_total: 3, head: Vec::new() };
        let r = ShellRun { output: (0..200).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n"), truncated: true, full: Some(full), ..run(Some(101), 48_000) };
        let rows = goes_with_next(&r, 80, &plain());
        assert_eq!(
            rows,
            [
                "All 5,031 lines are in .jev/outputs/1795952-cargo-test-workspace.log",
                "Your next message carries the last 200 lines, the 3 lines that look like errors",
                "from anywhere in it, and that file, so the model can read the rest.",
            ]
        );
        let lk = colour();
        assert!(goes_with_next(&r, 80, &lk)[0].contains(&lk.ink(".jev/outputs/1795952-cargo-test-workspace.log")));
        assert!(goes_with_next(&r, 20, &lk).iter().all(|row| display_width(row) <= 20));
    }

    #[test]
    fn every_row_fits_the_width() {
        let lk = colour();
        let long = "x".repeat(200);
        assert!(display_width(&head(&long, 30, &lk)) <= 30);
        let never = ShellRun { failed: Some(long), ..run(None, 0) };
        assert!(end(&never, 30, &lk).iter().all(|row| display_width(row) <= 30));
    }

    #[test]
    fn counts_and_times_read_easily() {
        assert_eq!((grouped(0), grouped(999), grouped(4912), grouped(1_234_567)), ("0".into(), "999".into(), "4,912".into(), "1,234,567".into()));
        assert_eq!(took_label(Duration::from_millis(48)), "0.0s");
        assert_eq!(took_label(Duration::from_millis(9_940)), "9.9s");
        assert_eq!(took_label(Duration::from_secs(125)), "2m05s");
    }
}
