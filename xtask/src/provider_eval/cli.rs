//! The `provider-eval` subcommands, in order:
//!
//! - `plan`: choose the sample and print call counts (no model calls)
//! - `run`: ask every provider every prompt (spends quota; needs `--yes`)
//! - `grade`: blind-grade the answers (spends quota; needs `--yes`)
//! - `report`: tables and `report.md` (no model calls)
//! - `audit`: compare arms (router against a pinned baseline) from audit logs (no model calls)

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::answers::{call_ask, pending_answers, run_answers, snapshot_problem};
use super::argparse::{self, Opt, Parsed, Stop, Takes};
use super::audit_report::build_report as build_audit_report;
use super::config::{ask_bin, data_dir, out_root, DEFAULT_GRADER};
use super::data::load_graded_items;
use super::grading::{grading_jobs, pick_cross, read_grades, run_grading};
use super::helpers::{parse_spec, read_jsonl};
use super::plan::{build_plan, format_plan, Plan, PlanRequest};
use super::pyjson::dumps;
use super::report::build_report;

const PROG: &str = "xtask provider-eval";
const USAGE: &str = "{plan,run,grade,report,audit} ...";

/// A command's result: the exit code, or a message printed to stderr with exit code 1.
type Outcome = Result<i32, String>;

fn load_plan(out_dir: &Path) -> Result<Plan, String> {
    let path = out_dir.join("plan.json");
    let text = std::fs::read_to_string(&path).map_err(|_| format!("no plan at {}; run `plan` first", path.display()))?;
    let value: Value = serde_json::from_str(&text).map_err(|e| format!("bad plan at {}: {e}", path.display()))?;
    Ok(Plan::from_value(&value))
}

fn require_snapshot(path: &str) -> Result<(), String> {
    match snapshot_problem(Path::new(path)) {
        Some(problem) => Err(problem),
        None => Ok(()),
    }
}

fn nonempty(text: Option<&str>) -> Option<&str> {
    text.filter(|t| !t.is_empty())
}

/// The local date and time as `(date, date-time)` text, like Python's `isoformat`.
fn local_now() -> (String, String) {
    let tm = unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut tm);
        tm
    };
    let date = format!("{:04}-{:02}-{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday);
    let stamp = format!("{date}T{:02}:{:02}:{:02}", tm.tm_hour, tm.tm_min, tm.tm_sec);
    (date, stamp)
}

fn out_opt(required: bool) -> Opt {
    if required {
        Opt::required("--out", Takes::Text)
    } else {
        Opt::new("--out", Takes::Text)
    }
}

fn spend_opts() -> Vec<Opt> {
    vec![
        out_opt(true),
        Opt::new("--yes", Takes::Flag),
        Opt::new("--snapshot", Takes::Text),
        Opt::new("--workers", Takes::Int),
    ]
}

fn ask_bin_arg(a: &Parsed) -> String {
    nonempty(a.text("--ask-bin")).map(str::to_string).unwrap_or_else(|| ask_bin().display().to_string())
}

fn workers(a: &Parsed) -> usize {
    a.int("--workers").unwrap_or(2).max(1) as usize
}

fn cmd_plan(a: &Parsed) -> Outcome {
    let providers: Vec<String> = a.text("--providers").unwrap_or_default().split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    let grader = a.text("--grader").unwrap_or(DEFAULT_GRADER);
    let cross_grader = nonempty(a.text("--cross-grader"));
    for spec in providers.iter().map(String::as_str).chain([grader]).chain(cross_grader) {
        parse_spec(spec)?;
    }
    let types: Option<Vec<String>> = nonempty(a.text("--types")).map(|t| t.split(',').map(str::to_string).collect());
    let data = nonempty(a.text("--data")).map(PathBuf::from).unwrap_or_else(data_dir);
    let snapshot = nonempty(a.text("--snapshot")).map(PathBuf::from).unwrap_or_else(|| data.join("lunagraph-main"));
    let (today, now) = local_now();
    let per_type = a.int("--per-type").unwrap_or(5);
    if per_type < 0 {
        return Err("sample larger than population or is negative".to_string());
    }
    let plan = build_plan(
        &load_graded_items(&data),
        &PlanRequest {
            providers: &providers,
            per_type: per_type as usize,
            types: types.as_deref(),
            seed: a.int("--seed").unwrap_or(1),
            snapshot: &snapshot.display().to_string(),
            grader,
            cross_grader,
            cross_n: a.int("--cross-n").unwrap_or(10),
            created: now,
        },
    );
    let out = nonempty(a.text("--out")).map(PathBuf::from).unwrap_or_else(|| out_root().join(today));
    std::fs::create_dir_all(&out).map_err(|e| format!("cannot create {}: {e}", out.display()))?;
    let path = out.join("plan.json");
    std::fs::write(&path, dumps(&plan.to_j(), Some(1))).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    println!("{}\n\nwrote {}", format_plan(&plan), path.display());
    Ok(0)
}

fn confirm(a: &Parsed, plan: &Plan, spent: &str) -> bool {
    if !a.flag("--yes") {
        println!("{}", format_plan(plan));
        println!("\nDRY RUN: {spent}. Re-run with --yes to spend the quota.");
        return false;
    }
    true
}

fn log_line(line: &str) {
    println!("{line}");
}

fn cmd_run(a: &Parsed) -> Outcome {
    let out = PathBuf::from(a.text("--out").unwrap_or_default());
    let plan = load_plan(&out)?;
    let snapshot = nonempty(a.text("--snapshot")).map(str::to_string).unwrap_or_else(|| plan.snapshot.clone());
    let todo = pending_answers(&plan, &read_jsonl(&out.join("answers.jsonl"))).len();
    if !confirm(a, &plan, &format!("{todo} answer calls pending")) {
        return Ok(0);
    }
    require_snapshot(&snapshot)?;
    run_answers(&plan, &out, &ask_bin_arg(a), &snapshot, workers(a), &call_ask, &log_line);
    Ok(0)
}

fn cmd_grade(a: &Parsed) -> Outcome {
    let out = PathBuf::from(a.text("--out").unwrap_or_default());
    let plan = load_plan(&out)?;
    let snapshot = nonempty(a.text("--snapshot")).map(str::to_string).unwrap_or_else(|| plan.snapshot.clone());
    let grader = nonempty(a.text("--grader")).unwrap_or(&plan.grader).to_string();
    let cross = nonempty(a.text("--cross-grader")).map(str::to_string).or_else(|| plan.cross_grader.clone().filter(|c| !c.is_empty()));
    let baselines: Vec<String> = a.text("--baselines").unwrap_or("sonnet").split(',').map(str::to_string).collect();
    let answers = read_jsonl(&out.join("answers.jsonl"));
    let grades = read_grades(&out.join("grades.jsonl"));
    let ids: Vec<String> = plan.items.iter().map(|i| i.id.clone()).collect();
    let cross_ids = match &cross {
        Some(_) => pick_cross(&ids, a.int("--cross-n").unwrap_or(plan.cross_n), plan.seed),
        None => Default::default(),
    };
    let n_main = grading_jobs(&plan, &answers, &grades, &grader, None, &baselines).len();
    let n_cross = cross.as_ref().map_or(0, |c| grading_jobs(&plan, &answers, &grades, c, Some(&cross_ids), &baselines).len());
    if !confirm(a, &plan, &format!("{n_main} grader calls ({grader}) + {n_cross} cross-grader calls")) {
        return Ok(0);
    }
    require_snapshot(&snapshot)?;
    let bin = ask_bin_arg(a);
    run_grading(&plan, &out, &bin, &snapshot, &grader, None, &baselines, workers(a), &call_ask, &log_line);
    if let Some(cross) = &cross {
        run_grading(&plan, &out, &bin, &snapshot, cross, Some(&cross_ids), &baselines, workers(a), &call_ask, &log_line);
    }
    Ok(0)
}

fn cmd_report(a: &Parsed) -> Outcome {
    let out = PathBuf::from(a.text("--out").unwrap_or_default());
    let plan = load_plan(&out)?;
    let text = build_report(&plan, &read_jsonl(&out.join("answers.jsonl")), &read_grades(&out.join("grades.jsonl")), a.text("--grader"));
    let path = out.join("report.md");
    std::fs::write(&path, &text).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    println!("{text}wrote {}", path.display());
    Ok(0)
}

fn cmd_audit(arms: &[(String, String)]) -> Outcome {
    for (_, path) in arms {
        if !Path::new(path).is_file() {
            return Err(format!("no audit log at {path}"));
        }
    }
    print!("{}", build_audit_report(arms).map_err(|e| e.to_string())?);
    Ok(0)
}

fn parse_arm(text: &str) -> Result<(String, String), String> {
    match text.split_once('=') {
        Some((label, path)) if !label.is_empty() && !path.is_empty() => Ok((label.to_string(), path.to_string())),
        _ => Err("an arm is LABEL=PATH, for example router=router-audit.jsonl".to_string()),
    }
}

fn plan_opts() -> Vec<Opt> {
    vec![
        out_opt(false),
        Opt::required("--providers", Takes::Text),
        Opt::default("--per-type", Takes::Int, "5"),
        Opt::new("--types", Takes::Text),
        Opt::new("--snapshot", Takes::Text),
        Opt::new("--data", Takes::Text),
        Opt::default("--seed", Takes::Int, "1"),
        Opt::default("--grader", Takes::Text, DEFAULT_GRADER),
        Opt::new("--cross-grader", Takes::Text),
        Opt::default("--cross-n", Takes::Int, "10"),
    ]
}

fn with_spend(extra: Vec<Opt>) -> Vec<Opt> {
    let mut opts = spend_opts();
    opts.push(Opt::new("--ask-bin", Takes::Text));
    opts.extend(extra);
    opts
}

fn finish(outcome: Outcome) -> i32 {
    match outcome {
        Ok(code) => code,
        Err(message) => {
            eprintln!("{message}");
            1
        }
    }
}

/// Entry point of `cargo xtask provider-eval`; returns the exit code.
pub fn main(args: &[String]) -> anyhow::Result<i32> {
    let Some(cmd) = args.first() else {
        return Ok(argparse::report(PROG, USAGE, Stop::Usage("the following arguments are required: cmd".to_string())));
    };
    let rest = &args[1..];
    let usage = |stop: Stop| argparse::report(&format!("{PROG} {cmd}"), "[-h] [options]", stop);
    let code = match cmd.as_str() {
        "plan" => match argparse::parse(&[], &plan_opts(), rest) {
            Ok(a) => finish(cmd_plan(&a)),
            Err(stop) => usage(stop),
        },
        "run" => match argparse::parse(&[], &with_spend(vec![]), rest) {
            Ok(a) => finish(cmd_run(&a)),
            Err(stop) => usage(stop),
        },
        "grade" => {
            let extra = vec![
                Opt::new("--grader", Takes::Text),
                Opt::new("--cross-grader", Takes::Text),
                Opt::new("--cross-n", Takes::Int),
                Opt::default("--baselines", Takes::Text, "sonnet"),
            ];
            match argparse::parse(&[], &with_spend(extra), rest) {
                Ok(a) => finish(cmd_grade(&a)),
                Err(stop) => usage(stop),
            }
        }
        "report" => match argparse::parse(&[], &[out_opt(true), Opt::new("--grader", Takes::Text)], rest) {
            Ok(a) => finish(cmd_report(&a)),
            Err(stop) => usage(stop),
        },
        "audit" => match argparse::parse(&[], &[Opt::required("--arm", Takes::Repeated)], rest) {
            Ok(a) => {
                let arms: Result<Vec<_>, String> = a.many("--arm").iter().map(|t| parse_arm(t)).collect();
                match arms {
                    Ok(arms) => finish(cmd_audit(&arms)),
                    Err(message) => usage(Stop::Usage(format!("argument --arm: {message}"))),
                }
            }
            Err(stop) => usage(stop),
        },
        other => argparse::report(
            PROG,
            USAGE,
            Stop::Usage(format!("argument cmd: invalid choice: '{other}' (choose from 'plan', 'run', 'grade', 'report', 'audit')")),
        ),
    };
    Ok(code)
}
