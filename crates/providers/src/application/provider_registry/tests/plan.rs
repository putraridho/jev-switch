//! Plan utilization readings and their persistence.

use super::*;
use kael_backend::PlanUsage;

#[test]
fn fixture_turns_keep_supplied_account_readings() {
    let mut rt = runtime();
    let plan = PlanUsage::single("five_hour", 0.42, None);
    rt.note_plan(Codex, plan.clone());
    rt.after_turn(Codex);
    assert_eq!(rt.plan.get(&Codex), Some(&plan));
}

    #[test]
    fn plan_utilization_reports_the_latest_reading() {
        let mut rt = runtime();
        assert_eq!(rt.plan_utilization(Claude), None);
        rt.note_plan(Claude, PlanUsage::single("5h", 0.4, None));
        rt.note_plan(Claude, PlanUsage::single("5h", 0.7, None));
        assert_eq!(rt.plan_utilization(Claude), Some(0.7));
        assert_eq!(rt.plan_utilization(Codex), None);
        rt.note_plan(Codex, PlanUsage::single("5h", 0.9, Some(1)));
        assert_eq!(rt.plan_utilization(Codex), None);
    }

    #[test]
    fn a_background_gemini_reading_counts_at_once_and_is_kept_after_a_gemini_turn() {
        let mut rt = runtime();
        rt.note_plan(Gemini, PlanUsage::single("five_hour", 0.1, None));
        *rt.gemini_plan.reading.lock().unwrap() = Some(PlanUsage::single("seven_day", 0.6, None));
        assert_eq!(rt.plan_utilization(Gemini), Some(0.6));
        assert_eq!(rt.plan.get(&Gemini).map(|p| p.utilization), Some(0.1));
        rt.after_turn(Gemini);
        assert_eq!(rt.plan.get(&Gemini).map(|p| p.utilization), Some(0.6));
    }

    #[test]
    fn a_background_codex_reading_counts_at_once() {
        let mut rt = runtime();
        rt.note_plan(Codex, PlanUsage::single("43200m", 0.13, Some(1)));
        assert_eq!(rt.plan_utilization(Codex), None, "expired saved reading is ignored");
        *rt.codex_plan.reading.lock().unwrap() = Some(PlanUsage::single("43200m", 0.05, None));
        assert_eq!(rt.plan_utilization(Codex), Some(0.05));
    }

    #[test]
    fn jitera_codex_models_report_a_jitera_plan_label() {
        let mut rt = runtime();
        assert_eq!(rt.plan_label(Codex), None);
        rt.avail.iter_mut().find(|a| a.provider == Codex).unwrap().models = Some(vec!["jitera".into(), "jitera-small".into()]);
        assert_eq!(rt.plan_label(Codex).as_deref(), Some("jitera"));
    }

    #[test]
    fn new_readings_are_saved_and_a_restart_loads_them() {
        let dir = std::env::temp_dir().join(format!("jev-plan-rt-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("plan-usage.json");
        let mut rt = runtime();
        rt.plan_path = Some(path.clone());
        rt.note_plan(Claude, PlanUsage::single("five_hour", 0.4, None));
        assert_eq!(crate::infrastructure::plan_store::load(&path).get(&Claude).map(|p| p.utilization), Some(0.4));
        std::fs::remove_file(&path).unwrap();
        rt.note_plan(Claude, PlanUsage::single("five_hour", 0.4, None));
        assert!(!path.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
