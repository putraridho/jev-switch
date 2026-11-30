use super::*;
use crate::render::look::Look;

    #[test]
    fn a_sent_message_sits_beside_you_in_the_speaker_column_with_no_band() {
        assert_eq!(sent_block("fix it", true, Some("6:27 PM"), OFF, 40), "you    fix it\n", "no stamp without colour");
        assert_eq!(sent_block("one\ntwo", false, None, OFF, 20), "\nyou    one\n       two\n", "a blank row sets it apart");
        let lk = Look::new(ON);
        let on = sent_block("x", false, Some("6:27 PM"), ON, 40);
        let rows: Vec<&str> = on.lines().collect();
        assert_eq!(rows[0], "", "a blank row above, not a band");
        assert!(!on.contains("\x1b[48;"), "nothing is filled: {on:?}");
        assert!(rows[1].starts_with(&lk.faint("you")) && rows[1].contains(&lk.ink("x")), "{:?}", rows[1]);
        assert!(strip_ansi(rows[1]).starts_with("you    x") && strip_ansi(rows[1]).ends_with("6:27 PM"), "{:?}", strip_ansi(rows[1]));
        assert!(rows[1].ends_with(&lk.faint("6:27 PM")), "the stamp is faint");
        assert_eq!(crate::render::display_width(&strip_ansi(rows[1])), 39);
        let long = sent_block(&"word ".repeat(20), true, Some("6:27 PM"), ON, 40);
        assert!(long.lines().all(|r| crate::render::display_width(&strip_ansi(r)) <= 39), "wrapped clear of the stamp: {long}");
        assert!(long.lines().skip(1).filter(|r| !r.is_empty()).all(|r| strip_ansi(r).starts_with("       word")), "continuations under an empty gutter: {long}");
    }


    #[test]
    fn a_route_row_is_a_step_naming_the_provider_and_why() {
        let f = RouteFacts { provider: "codex".into(), model: "gpt-6.1-sol".into(), reason: "task: feature (0.9) → codex gpt-6.1-sol; first turn".into(), ..RouteFacts::default() };
        assert_eq!(route_row(&f, OFF, 80), "       → route  codex · gpt-6.1-sol   feature · first turn");
        let on = route_row(&f, ON, 80);
        let lk = Look::new(ON);
        assert_eq!(on, format!("       {} {}", lk.secondary("→"), lk.secondary("route  codex · gpt-6.1-sol   feature · first turn")), "a step, the provider not coloured");
    }
