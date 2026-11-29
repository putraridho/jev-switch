//! The setting sheets: what `/model`, `/mode`, `/effort`, `/orchestrate`, `/thinking` and
//! `/profile` show when asked without an argument. Each opens under a bright titled rule
//! ([`look::menu_top`]), lists the choices in groups with the current one marked
//! ([`look::list_row`]), puts its detail below a dashed rule and ends with the commands
//! that change it as keycaps. The sheets only show; the commands themselves set.

use crate::render::look::{self, Look, Role};
use crate::render::{display_width, truncate_to_width};
use crate::repl::session::Repl;
use jev_catalog::domain::model_table as catalog;
use jev_catalog::domain::model_table::{Billing, Tier};
use jev_orchestration::domain::orchestration_gate::GateSettings;
use jev_routing::domain::decide::Pin;
use jev_shared::domain::wording::human_count;
use jev_shared::infrastructure::env_file as envfile;
use jev_shared::ProviderId;
use jev_turn::domain::effort::EffortSetting;

/// The widest a sheet is drawn, however wide the terminal.
const SHEET_MAX: usize = 76;

/// How a row reads besides selected or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::repl) enum Tone {
    /// Ink when selected, secondary otherwise.
    Plain,
    /// Amber: a choice where nothing asks the person first (`auto` mode).
    Decide,
    /// Faint: there, but not usable now (no login, above the repo's limit).
    Off,
}

/// One choice: its name, what it does (may carry painted pieces such as a meter) and how
/// it reads.
pub(in crate::repl) struct Row {
    pub name: String,
    pub about: String,
    pub current: bool,
    pub tone: Tone,
}

impl Row {
    pub fn new(name: impl Into<String>, about: impl Into<String>, current: bool) -> Self {
        Self { name: name.into(), about: about.into(), current, tone: Tone::Plain }
    }
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
}

/// A run of rows under an optional faint label (`CLAUDE · PLAN`).
pub(in crate::repl) struct Group {
    pub label: Option<String>,
    pub rows: Vec<Row>,
}

/// What a sheet holds besides its choices.
#[derive(Default)]
pub(in crate::repl) struct Sheet<'a> {
    pub title: &'a str,
    pub right: String,
    pub groups: Vec<Group>,
    /// Faint lines right under the choices, at the column of their descriptions.
    pub note: Vec<String>,
    /// Already-drawn blocks after the choices (titled with [`look::section`]).
    pub blocks: Vec<String>,
    /// Lines below the dashed rule.
    pub detail: Vec<String>,
    pub keys: Vec<(&'a str, &'a str)>,
}

/// The width a sheet is drawn at in a terminal `width` wide.
pub(in crate::repl) fn sheet_width(width: usize) -> usize {
    width.clamp(20, SHEET_MAX)
}

/// `s` padded with spaces to `w` columns.
fn pad(s: &str, w: usize) -> String {
    format!("{s}{}", " ".repeat(w.saturating_sub(display_width(s))))
}

/// One row, marked and painted by its tone.
fn row_line(r: &Row, name_w: usize, width: usize, lk: &Look) -> String {
    let text = format!("{}{}", pad(&r.name, name_w), r.about);
    let text = text.trim_end();
    match r.tone {
        Tone::Plain => look::list_row(r.current, text, width, lk),
        Tone::Decide => truncate_to_width(&lk.decide(&format!("{}{text}", look::marker(r.current))), width),
        Tone::Off => truncate_to_width(&lk.faint(&format!("{}{text}", look::marker(r.current))), width),
    }
}

/// The sheet as text, every row cut to `width`.
pub(in crate::repl) fn render(sheet: &Sheet, width: usize, lk: &Look) -> String {
    let width = sheet_width(width);
    let name_w = sheet.groups.iter().flat_map(|g| &g.rows).map(|r| display_width(&r.name)).max().unwrap_or(0) + 2;
    let mut out = vec![look::menu_top(sheet.title, &sheet.right, width, lk), String::new()];
    for (i, g) in sheet.groups.iter().enumerate() {
        if i > 0 {
            out.push(String::new());
        }
        if let Some(label) = &g.label {
            out.push(truncate_to_width(&lk.faint(&look::caps(label)), width));
        }
        out.extend(g.rows.iter().map(|r| row_line(r, name_w, width, lk)));
    }
    let indent = " ".repeat(look::marker(false).len() + name_w);
    out.extend(sheet.note.iter().map(|n| truncate_to_width(&format!("{indent}{}", lk.faint(n)), width)));
    for block in &sheet.blocks {
        out.push(String::new());
        out.extend(block.lines().map(|l| truncate_to_width(l, width)));
    }
    if !sheet.detail.is_empty() {
        out.push(look::dashed(width, lk));
        out.extend(sheet.detail.iter().map(|d| truncate_to_width(d, width)));
    }
    if !sheet.keys.is_empty() {
        out.push(String::new());
        out.push(look::keys(&sheet.keys, width, lk));
    }
    out.join("\n")
}

/// A percentage as the ten-dot meter and the number: `●●●●○○○○○○  42%`.
fn plan_meter(pct: u8, lk: &Look) -> String {
    format!("{}  {}", look::meter(pct, lk), lk.secondary(&format!("{pct:>3}%")))
}

fn tier_word(t: Tier) -> &'static str {
    match t {
        Tier::Top => "top",
        Tier::Everyday => "everyday",
        Tier::Light => "light",
    }
}

// ---------------------------------------------------------------- /model

/// One model as `/model` lists it.
pub(in crate::repl) struct ModelFacts {
    pub spec: &'static catalog::ModelSpec,
    pub usable: bool,
}

/// One provider's models and how much of its plan is used.
pub(in crate::repl) struct ProviderFacts {
    pub provider: ProviderId,
    pub plan_used: Option<f64>,
    pub models: Vec<ModelFacts>,
}

fn model_about(spec: &catalog::ModelSpec) -> String {
    let mut about = format!("{} · {}", tier_word(spec.tier), human_count(spec.context_tokens));
    if spec.very_hard_only {
        about.push_str(" · very hard only");
    }
    match spec.billing {
        Billing::Credits => about.push_str(" · credits"),
        Billing::PerToken | Billing::Subscription => {}
    }
    about
}

/// `/model`: auto, then each provider's models under its name, the plan meter on the
/// group's first row, the pin's meaning below the dashed rule.
pub(in crate::repl) fn model_sheet(pin: &Pin, providers: &[ProviderFacts], width: usize, lk: &Look) -> String {
    let about_w = providers.iter().flat_map(|p| &p.models).map(|m| display_width(&model_about(m.spec))).max().unwrap_or(0) + 2;
    let mut groups = vec![Group { label: None, rows: vec![Row::new("auto", "the router picks per turn", *pin == Pin::Auto)] }];
    for p in providers {
        let paid = p.models.iter().all(|m| m.spec.billing == Billing::PerToken);
        let label = if paid { format!("{} · paid per token", p.provider) } else { p.provider.to_string() };
        let rows = p
            .models
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let about = model_about(m.spec);
                let meter = p.plan_used.filter(|_| i == 0).map(|u| plan_meter((u * 100.0).round().clamp(0.0, 100.0) as u8, lk));
                let about = match meter {
                    Some(meter) => format!("{}{meter}", pad(&about, about_w)),
                    None => about,
                };
                let current = matches!(pin, Pin::Model(pp, id) if *pp == p.provider && id == m.spec.id);
                Row::new(m.spec.id, about, current).tone(if m.usable { Tone::Plain } else { Tone::Off })
            })
            .collect();
        groups.push(Group { label: Some(label), rows });
    }
    let detail = match pin {
        Pin::Auto => "Each turn goes to the model that suits it, from the plans you can use.".to_string(),
        Pin::Provider(p) => format!("Any {p} model: the best one for each turn is chosen."),
        Pin::Model(p, id) => match providers.iter().flat_map(|f| &f.models).find(|m| m.spec.provider == *p && m.spec.id == id) {
            Some(m) if m.usable => format!("Every turn goes to {id} ({p}), context up to {}.", human_count(m.spec.context_tokens)),
            Some(_) => format!("Every turn goes to {id} ({p}); it is not usable right now."),
            None => format!("Every turn goes to {id} ({p})."),
        },
    };
    let sheet = Sheet {
        title: "model",
        right: format!("now {pin}"),
        groups,
        detail: vec![detail],
        keys: vec![("/model auto", "router picks"), ("/model <provider>", "any of its models"), ("/model <provider>:<model>", "this one")],
        ..Sheet::default()
    };
    render(&sheet, width, lk)
}

// ---------------------------------------------------------------- /effort

/// `/effort`: the five settings, the levels as three-dot meters, and what the setting does
/// per provider (`detail`, the effort screen's own lines) below the dashed rule.
pub(in crate::repl) fn effort_sheet(setting: EffortSetting, detail: &str, width: usize, lk: &Look) -> String {
    use jev_backend::Effort;
    let level = |n: usize, about: &str| format!("{}  {about}", look::dots(n, 3, Role::Ink, lk));
    let fixed = |e: Effort| setting == EffortSetting::Fixed(e);
    let rows = vec![
        Row::new("default", "each CLI's own setting", setting == EffortSetting::Default),
        Row::new("auto", "follows the model's tier: light low, top high", setting == EffortSetting::Auto),
        Row::new("low", level(1, "fast, cheap"), fixed(Effort::Low)),
        Row::new("medium", level(2, ""), fixed(Effort::Medium)),
        Row::new("high", level(3, "slow, thorough"), fixed(Effort::High)),
    ];
    let detail = detail.lines().map(|l| l.strip_prefix("  ").unwrap_or(l).to_string()).collect();
    let sheet = Sheet {
        title: "effort",
        right: "/effort".into(),
        groups: vec![Group { label: None, rows }],
        detail,
        keys: vec![("/effort <setting>", "set it")],
        ..Sheet::default()
    };
    render(&sheet, width, lk)
}

// ---------------------------------------------------------------- /orchestrate

/// What `/orchestrate` shows besides on or off.
pub(in crate::repl) struct OrchestrateFacts {
    pub on: bool,
    pub gate: GateSettings,
    /// The top models that could plan now.
    pub planners: Vec<&'static str>,
}

/// `/orchestrate`: on (with the cutoff as a dot meter) or off, then who plans and how
/// workers land their work.
pub(in crate::repl) fn orchestrate_sheet(f: &OrchestrateFacts, width: usize, lk: &Look) -> String {
    let w = sheet_width(width);
    let cutoff = f.gate.cutoff;
    let line = format!(
        "team when a request scores over {} {}",
        look::dots((cutoff * 10.0).round() as usize, 10, Role::Ink, lk),
        lk.ink(&format!("{cutoff:.2}"))
    );
    let rows = vec![Row::new("on", line, f.on), Row::new("off", "one model per turn, never a team", !f.on)];
    let mut planner = vec![
        look::section("planner", "", w, lk),
        String::new(),
        lk.secondary("a top model: the turn's own when it can take the delegate tool"),
    ];
    planner.push(lk.secondary(if f.gate.require_top {
        "a multi-part request on an everyday route stays with one model"
    } else {
        "a multi-part request on an everyday route gets a top planner"
    }));
    if !f.planners.is_empty() {
        planner.push(lk.ink(&f.planners.join(" · ")));
    }
    let workers = [
        look::section("workers", "", w, lk),
        String::new(),
        lk.secondary("each works in its own worktree"),
        lk.secondary("work whose tests pass lands on its own"),
        lk.secondary("JEV_AUTO_MERGE=0 sends every result to review"),
    ];
    let sheet = Sheet {
        title: "orchestrate",
        right: "/orchestrate".into(),
        groups: vec![Group { label: None, rows }],
        note: vec!["JEV_ORCH_TRIGGER_P moves the line · lower means teams more often".into()],
        blocks: vec![planner.join("\n"), workers.join("\n")],
        detail: vec![lk.faint("Kept for the next session.")],
        keys: vec![("/orchestrate on", "teams when it pays"), ("/orchestrate off", "never")],
    };
    render(&sheet, width, lk)
}

// ---------------------------------------------------------------- /thinking

/// `/thinking`: whether the model's whole reasoning is printed.
pub(in crate::repl) fn thinking_sheet(on: bool, width: usize, lk: &Look) -> String {
    let rows = vec![
        Row::new("on", "print the model's whole reasoning", on),
        Row::new("off", "its latest line on the working row, one trace line after", !on),
    ];
    let sheet = Sheet {
        title: "thinking",
        right: "/thinking".into(),
        groups: vec![Group { label: None, rows }],
        detail: vec![lk.faint("Kept for the next session.")],
        keys: vec![("/thinking on", "show"), ("/thinking off", "fold")],
        ..Sheet::default()
    };
    render(&sheet, width, lk)
}

// ---------------------------------------------------------------- facts from the session

impl Repl {
    /// The look for command output.
    pub(in crate::repl) fn sheet_look(&self) -> Look {
        Look::new(self.out_style())
    }

    /// `/model` with no argument.
    pub(in crate::repl) fn model_sheet(&self) -> String {
        let usable = self.engine.runtime.usable(self.now());
        let providers: Vec<ProviderFacts> = jev_shared::ALL_PROVIDERS
            .into_iter()
            .map(|p| ProviderFacts {
                provider: p,
                plan_used: self.engine.runtime.plan_utilization(p),
                models: catalog::models().iter().filter(|m| m.provider == p).map(|m| ModelFacts { spec: m, usable: usable.contains(m) }).collect(),
            })
            .collect();
        model_sheet(self.engine.pin(), &providers, self.console.width(), &self.sheet_look())
    }

    /// `/effort`: the sheet around the effort screen's own lines.
    pub(in crate::repl) fn effort_sheet(&self, detail: &str) -> String {
        effort_sheet(self.engine.effort(), detail, self.console.width(), &self.sheet_look())
    }

    /// `/orchestrate` with no argument.
    pub(in crate::repl) fn orchestrate_sheet(&self) -> String {
        // The same settings the engine was built with (`app::code::setup`).
        let gate = GateSettings::from_settings(envfile::lookup("JEV_ORCH_TRIGGER_P").as_deref(), envfile::lookup("JEV_ORCH_REQUIRE_TOP").as_deref());
        let usable = self.engine.runtime.usable(self.now());
        let planners = catalog::models().iter().filter(|m| m.tier == Tier::Top && usable.contains(m)).map(|m| m.id).collect();
        let facts = OrchestrateFacts { on: self.engine.orchestrate(), gate, planners };
        orchestrate_sheet(&facts, self.console.width(), &self.sheet_look())
    }

    /// `/thinking` with no argument.
    pub(in crate::repl) fn thinking_sheet(&self) -> String {
        thinking_sheet(self.console.show_thinking(), self.console.width(), &self.sheet_look())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::{strip_ansi, ColorDepth, Style};

    fn plain() -> Look {
        Look::with(Style::off(), ColorDepth::TrueColor, false)
    }

    fn spec(id: &str) -> &'static catalog::ModelSpec {
        catalog::models().iter().find(|m| m.id == id).unwrap()
    }

    #[test]
    fn model_sheet_groups_providers_and_marks_the_pin() {
        let providers = vec![
            ProviderFacts {
                provider: ProviderId::Claude,
                plan_used: Some(0.42),
                models: vec![ModelFacts { spec: spec("claude-opus-5-5"), usable: true }, ModelFacts { spec: spec("claude-sonnet-5-5"), usable: true }],
            },
            ProviderFacts { provider: ProviderId::DeepSeek, plan_used: None, models: vec![ModelFacts { spec: spec("deepseek-v4-pro"), usable: false }] },
        ];
        let pin = Pin::Model(ProviderId::Claude, "claude-opus-5-5".into());
        let text = model_sheet(&pin, &providers, 90, &plain());
        let expected = "\
━━ MODEL ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ now claude:claude-opus-5-5

  auto               the router picks per turn

CLAUDE
▸ claude-opus-5-5    top · 1M       ●●●●●●●●●●   42%
  claude-sonnet-5-5  everyday · 1M

DEEPSEEK · PAID PER TOKEN
  deepseek-v4-pro    top · 1M
┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄
Every turn goes to claude-opus-5-5 (claude), context up to 1M.

[/model auto] router picks   [/model <provider>] any of its models";
        assert_eq!(text, expected);
        assert!(text.lines().all(|l| display_width(l) <= SHEET_MAX));
    }

    #[test]
    fn model_sheet_paints_the_meter_and_fades_what_cannot_run() {
        let lk = Look::with(Style::on(), ColorDepth::TrueColor, false);
        let providers = vec![ProviderFacts { provider: ProviderId::Codex, plan_used: Some(0.18), models: vec![ModelFacts { spec: spec("gpt-6.1-sol"), usable: false }] }];
        let text = model_sheet(&Pin::Auto, &providers, 80, &lk);
        assert!(text.contains("\x1b[38;2;138;132;120m"), "faint row: {text:?}");
        assert!(strip_ansi(&text).contains("▸ auto"));
        assert!(strip_ansi(&text).contains("18%"));
    }

    #[test]
    fn effort_sheet_shows_levels_as_dots_and_keeps_the_screen_below() {
        let text = effort_sheet(EffortSetting::Auto, "  effort: auto\n    claude    light 2K", 60, &plain());
        let expected = "\
━━ EFFORT ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ /effort

  default  each CLI's own setting
▸ auto     follows the model's tier: light low, top high
  low      ●●●  fast, cheap
  medium   ●●●
  high     ●●●  slow, thorough
┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄
effort: auto
  claude    light 2K

[/effort <setting>] set it";
        assert_eq!(text, expected);
    }

    #[test]
    fn orchestrate_sheet_draws_the_cutoff_and_the_team() {
        let facts = OrchestrateFacts { on: true, gate: GateSettings::default(), planners: vec!["claude-opus-5-5", "gpt-6.1-sol"] };
        let text = orchestrate_sheet(&facts, 72, &plain());
        let expected = "\
━━ ORCHESTRATE ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ /orchestrate

▸ on   team when a request scores over ●●●●●●●●●● 0.60
  off  one model per turn, never a team
       JEV_ORCH_TRIGGER_P moves the line · lower means teams more often

PLANNER ────────────────────────────────────────────────────────────────

a top model: the turn's own when it can take the delegate tool
a multi-part request on an everyday route gets a top planner
claude-opus-5-5 · gpt-6.1-sol

WORKERS ────────────────────────────────────────────────────────────────

each works in its own worktree
work whose tests pass lands on its own
JEV_AUTO_MERGE=0 sends every result to review
┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄
Kept for the next session.

[/orchestrate on] teams when it pays   [/orchestrate off] never";
        assert_eq!(text, expected);
        let lk = Look::with(Style::on(), ColorDepth::TrueColor, false);
        let painted = orchestrate_sheet(&facts, 72, &lk);
        assert_eq!(painted.matches("\x1b[38;2;74;72;68m●●●●").count(), 1, "four empty dots after six filled");
    }

    #[test]
    fn thinking_sheet_marks_the_setting_and_fits_narrow_terminals() {
        let text = thinking_sheet(false, 24, &plain());
        assert!(text.lines().all(|l| display_width(l) <= 24), "{text}");
        assert!(text.contains("▸ off"), "{text}");
        assert!(text.starts_with("━━ THINKING ━"), "{text}");
    }
}
