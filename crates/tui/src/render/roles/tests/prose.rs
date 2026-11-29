use super::*;
use crate::render::look::Look;

    #[test]
    fn thinking_shows_its_first_lines_under_an_empty_gutter_and_counts_the_rest() {
        assert_eq!(thinking_block("one\n\ntwo", OFF, 80), "       thought\n         one\n         two");
        let long = thinking_block("a\nb\nc\nd\ne", OFF, 80);
        assert_eq!(long, "       thought\n         a\n         b\n         c\n         … 2 more lines of thinking");
        assert_eq!(thought_row("check the\ncallers", OFF, 80), "       thought · check the callers");
        assert_eq!(thought_row("", OFF, 80), "       thought");
        let long = "word ".repeat(40);
        let rows = thought_row(&long, OFF, 40);
        assert!(rows.lines().count() > 1, "a long thought wraps: {rows}");
        assert!(rows.lines().all(|r| crate::render::display_width(r) <= 40), "{rows}");
        assert_eq!(rows.split_whitespace().filter(|w| *w == "word").count(), 40, "nothing is cut");
        assert!(thinking_block("a\nb\nc\nd", OFF, 80).ends_with("… 1 more line of thinking"));
        assert!(thought_row("x", ON, 80).contains(&Look::new(ON).faint("thought · ")), "faint");
    }


    #[test]
    fn narration_is_faint_and_the_answer_sits_under_its_speaker() {
        assert_eq!(narration("Let me look.\n", OFF, 80), "       Let me look.");
        assert!(narration("x", ON, 80).contains(&Look::new(ON).faint("x")), "faint: the answer is what reads first");
        assert_eq!(answer_panel("One.\n\nTwo.\n", "codex", OFF, 80), "\ncodex  One.\n\n       Two.");
        assert_eq!(answer_panel("One.", "", OFF, 80), "\n       One.");
        assert!(answer_panel("One.", "opus", ON, 80).contains(&Look::new(ON).faint("opus")));
        assert_eq!(answer_block("The answer.\n", 0), "\nThe answer.");
        assert_eq!(answer_block("One.\n\nTwo.\n", 2), "\n  One.\n\n  Two.");
        no_esc(&strip_ansi(&narration("a", ON, 80)));
    }

    #[test]
    fn the_speaker_is_the_model_family_or_the_provider() {
        assert_eq!(speaker_name("claude", "claude-opus-5-5"), "opus");
        assert_eq!(speaker_name("claude", "sonnet-5-5"), "sonnet");
        assert_eq!(speaker_name("claude", ""), "claude");
        assert_eq!(speaker_name("codex", "gpt-6.1-sol"), "codex");
        assert_eq!(speaker_name("antigravity", "gemini-3"), "agy");
        assert_eq!(speaker_name("deepseek", "v4"), "deepse", "cut to the column");
        assert_eq!(speaker_from_label("codex · gpt-6.1-sol"), "codex");
        assert_eq!(speaker_from_label("claude · claude-opus-5-5"), "opus");
        assert_eq!(speaker_from_label("thinking"), "");
    }
