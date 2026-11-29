use super::*;
use jev_doctor::domain::diagnose as doctor;
use crate::render as uifmt;
use crate::render::Style;
use super::super::doctor::{doctor_text, has_problem};

#[test]
fn the_doctor_screen_counts_in_its_title_and_puts_problems_first() {
    let inputs = doctor::Inputs { avail: vec![av(Claude, State::NotLoggedIn)], jev_key_present: false, ..doctor::Inputs::default() };
    let report = doctor::diagnose(&inputs);
    assert!(has_problem(&report));
    let text = doctor_text(&report, Style::off(), 80);
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines[0].starts_with("DOCTOR ─") && lines[0].contains(" TO FIX"), "{text}");
    assert!(lines[2].starts_with("✗ "), "the worst first: {text}");
    assert!(text.contains("$ claude auth login"), "{text}");
    assert!(text.contains("No provider is ready"), "{text}");
    assert!(text.trim_end().ends_with(report.routing_note.trim_end()), "the routing note closes it: {text}");
    assert_eq!(uifmt::strip_ansi(&doctor_text(&report, Style::on(), 80)), text);
    for l in doctor_text(&report, Style::on(), 40).lines().take(2) {
        assert!(uifmt::display_width(&uifmt::strip_ansi(l)) <= 40, "{l:?}");
    }

    let fine = doctor::diagnose(&doctor::Inputs { avail: vec![av(Claude, State::Ready), av(Codex, State::Ready)], jev_key_present: true, ..doctor::Inputs::default() });
    assert!(!has_problem(&fine));
}
