use super::*;

    #[test]
    fn tables_are_aligned_in_columns() {
        let t = "| name | n |\n|:--|--:|\n| alpha | 1 |\n| b | 100 |";
        let out = answer_text(t, ON, 80);
        assert_eq!(strip_ansi(&out), "name     n\n─────  ───\nalpha    1\nb      100");
        assert!(out.starts_with("\x1b[1mname\x1b[0m"), "{out:?}");
        assert!(out.contains(&lk().rule_ink("─────  ───")), "{out:?}");
        let wide = answer_text("| a | b |\n|:-:|---|\n| 日本 | x |", ON, 80);
        assert_eq!(strip_ansi(&wide), " a    b\n────  ─\n日本  x");
        let mixed = answer_text("before\n| a | b |\n|---|---|\n| 1 |\nafter", ON, 80);
        assert_eq!(strip_ansi(&mixed), "before\na  b\n─  ─\n1\nafter");
    }

    #[test]
    fn wide_tables_wrap_inside_their_columns() {
        let wide = "| a | b |\n|---|---|\n| a very long cell that does not fit | x |\n| `y` | z |";
        let out = strip_ansi(&answer_text(wide, ON, 20));
        assert_eq!(out, "a                  b\n─────────────────  ─\na very long cell   x\nthat does not fit\n─────────────────  ─\ny                  z");
    }

    #[test]
    fn tables_with_too_many_columns_are_stacked() {
        let t = "| first | second | third |\n|---|---|---|\n| one two three | four five six | seven |";
        let out = strip_ansi(&answer_text(t, ON, 20));
        assert_eq!(out, "first: one two three\nsecond: four five\nsix\nthird: seven");
    }

    #[test]
    fn long_code_lines_wrap_instead_of_being_cut() {
        let out = strip_ansi(&answer_text("```\nalpha beta gamma delta\n```", ON, 16));
        assert_eq!(out, "    alpha beta gamma\n    delta");
    }

    #[test]
    fn malformed_tables_are_left_alone() {
        for t in ["| a | b |", "| a | b |\n| 1 | 2 |", "| a | b |\n|---|\n| 1 | 2 |", "| a |\n|---|\n| 1 | 2 | 3 |", "|\n|"] {
            assert_eq!(answer_text(t, ON, 80), t, "{t:?}");
        }
    }
