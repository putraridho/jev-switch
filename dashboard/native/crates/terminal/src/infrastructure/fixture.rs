//! The design's terminal (T1 to T4): a `pnpm test` run in a zsh tab, a dev server and a
//! `cargo watch` Claude left running. Nothing here starts a process; the screens are fixed.

use std::sync::Arc;

use crate::application::ports::{Display, Drive, Process, Spawn, SpawnError, Spawner, Wake};
use crate::domain::screen::{Cell, Row, Run, Snapshot};
use crate::domain::tone::Tone;

/// A line the design draws: its tone and its words.
type Line = (Tone, bool, &'static str);

/// The zsh tab: the failing test run.
const TEST_RUN: [Line; 10] = [
    (Tone::Ink, false, "$ pnpm test --filter settings"),
    (Tone::Muted, false, " RUN  v3.2.4  dashboard"),
    (Tone::Added, false, " ✓ stores/settings.svelte.test.ts  (6 tests)  41ms"),
    (Tone::Added, false, " ✓ screens/Settings.test.ts > renders the Theme control  88ms"),
    (Tone::Alert, true, " ✗ screens/Settings.test.ts > keeps the choice after reload"),
    (Tone::Ink, false, "   AssertionError: expected 'system' to be 'dark'"),
    (Tone::Ink, false, "    ❯ screens/Settings.test.ts:48:31"),
    (Tone::Ink, false, ""),
    (Tone::Muted, false, " Test Files  1 failed | 1 passed (2)"),
    (Tone::Muted, false, "      Tests  1 failed | 7 passed (8)"),
];

/// The dev server's tab.
const DEV_SERVER: [Line; 2] = [(Tone::Ink, false, "$ pnpm dev"), (Tone::Ink, false, "  VITE v7.1  ready in 412 ms")];

/// What Claude left running.
const WATCH: [Line; 2] = [(Tone::Muted, false, "[Running] cargo test -p jev-approval"), (Tone::Ink, false, "test domain::permission_rule::tests::empty_rules_deny ... ok")];

/// The design's process: a fixed screen, typing goes nowhere.
struct Design {
    shot: Arc<Snapshot>,
}

impl Drive for Design {
    fn write(&self, _: &[u8]) {}

    fn resize(&self, _: u16, _: u16) {}

    fn kill(&self) {}
}

impl Display for Design {
    fn snapshot(&self) -> Arc<Snapshot> {
        Arc::clone(&self.shot)
    }

    fn app_cursor(&self) -> bool {
        false
    }

    fn bracketed_paste(&self) -> bool {
        false
    }

    fn text(&self, from: Cell, to: Cell) -> String {
        let mut out = Vec::new();
        for (i, row) in self.shot.rows.iter().enumerate().skip(usize::from(from.row)).take(usize::from(to.row - from.row.min(to.row)) + 1) {
            let _ = i;
            out.push(row.text());
        }
        out.join("\n")
    }

    fn exit(&self) -> Option<i32> {
        None
    }
}

fn screen(lines: &[Line], prompt: bool) -> Arc<Snapshot> {
    let mut rows: Vec<Row> = lines
        .iter()
        .map(|(tone, bold, text)| Row { runs: if text.is_empty() { Vec::new() } else { vec![Run { text: (*text).to_owned(), tone: *tone, bold: *bold, underline: false, inverse: false }] } })
        .collect();
    if prompt {
        rows.push(Row { runs: vec![Run { text: "$ ".to_owned(), tone: Tone::Ink, bold: false, underline: false, inverse: false }] });
    }
    let cursor = prompt.then(|| (u16::try_from(rows.len() - 1).unwrap_or(0), 2));
    Arc::new(Snapshot { rows, cursor, cols: 120 })
}

/// The design's shells: `zsh` shows the test run, `pnpm` the dev server, `cargo` what Claude
/// started.
#[derive(Clone, Copy, Debug, Default)]
pub struct DesignShells;

impl Spawner for DesignShells {
    fn spawn(&self, spec: &Spawn, _: Wake) -> Result<Arc<dyn Process>, SpawnError> {
        let name = std::path::Path::new(&spec.program).file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let shot = match name.as_str() {
            "pnpm" => screen(&DEV_SERVER, false),
            "cargo" => screen(&WATCH, false),
            "empty" => screen(&[], true),
            _ => screen(&TEST_RUN, true),
        };
        Ok(Arc::new(Design { shot }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_test_run_ends_at_a_prompt_with_the_cursor() {
        let shot = screen(&TEST_RUN, true);
        assert_eq!(shot.rows.len(), 11);
        assert_eq!(shot.cursor, Some((10, 2)));
        assert_eq!(shot.rows[4].runs[0].tone, Tone::Alert);
    }
}
