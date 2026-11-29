use super::*;
use crate::render::look::Look;
use crate::render::ColorDepth;

    fn truecolor() -> Look {
        Look::with(ON, ColorDepth::TrueColor, crate::render::look::DARK)
    }

    #[test]
    fn tool_rows_are_steps_in_secondary_under_an_empty_gutter_with_paths_relative() {
        let row = tool_row("Read /p/src/a.rs", Path::new("/p"), OFF, 80);
        assert_eq!(row, "       → read   src/a.rs");
        assert_eq!(tool_row("Bash cargo test watch", Path::new("/p"), OFF, 80), "       → bash   cargo test watch");
        assert_eq!(tool_row("TodoWrite", Path::new("/p"), OFF, 80), "       → todowrite", "a long verb gets one space and no detail adds none");
        let styled = tool_row_in("Read /p/src/a.rs", Path::new("/p"), &truecolor(), 80);
        assert!(styled.contains("38;2;179;172;160"), "secondary: {styled:?}");
        assert_eq!(strip_ansi(&styled), row);
        assert!(crate::render::display_width(&tool_row(&"x".repeat(300), Path::new("/p"), OFF, 40)) <= 40);
    }


    #[test]
    fn delegation_has_its_own_mark_and_a_worker_result_says_who_did_what() {
        let row = tool_row("mcp__jev__delegate write the parser tests", Path::new("/p"), OFF, 80);
        assert_eq!(row, "       ⇉ write the parser tests");
        assert_eq!(tool_row("jev__delegate write the parser tests", Path::new("/p"), OFF, 80), "       ⇉ write the parser tests");
        assert_eq!(tool_row("Agent write the parser tests", Path::new("/p"), OFF, 80), "       ⇉ write the parser tests");
        assert_eq!(tool_row("spawn_agent write the parser tests", Path::new("/p"), OFF, 80), "       ⇉ write the parser tests");
        assert_eq!(tool_row("mcp__jev__delegate", Path::new("/p"), OFF, 80), "       ⇉ delegate");
        assert!(tool_row_in("Agent x", Path::new("/p"), &truecolor(), 80).contains("38;2;242;239;232"), "a hand-off is in ink");
        assert_eq!(tool_row("mcp__github__create_issue x", Path::new("/p"), OFF, 80), "       → github·create_issue x");
        let done = "worker w1 (gemini gemini-4-argon): done\nfiles changed (2):\n  a.rs +3 −1\nworker report:\nok";
        assert_eq!(tool_result_row("mcp__jev__delegate", true, done, OFF, 80).as_deref(), Some("                worker w1 · gemini gemini-4-argon · done · 2 files"));
        let failed = "worker w2 (codex gpt-6): FAILED\nerror: limit";
        let row = tool_result_row_in("mcp__jev__delegate", true, failed, &truecolor(), 80).unwrap_or_default();
        assert!(row.contains("\x1b[38;2;239;125;97mFAILED"), "{row:?}");
        assert!(!row.contains("✗"), "a worker that ran and reported is not a failed call: {row:?}");
        assert_eq!(display_tool("mcp__jev__show_diff"), "Show diff");
    }
