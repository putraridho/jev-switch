//! The architecture baseline ratchet: the per-check totals in tests/architecture_baseline/*.txt may
//! not grow compared with the parent commit (HEAD~1).
//!
//!     cargo xtask arch-ratchet
//!
//! Each baseline line is `check | ... | ... | count`; a check's total is the sum of its counts.

use anyhow::{bail, Result};
use std::collections::BTreeMap;
use std::path::Path;

const DIRECTORY: &str = "tests/architecture_baseline";

type Totals = BTreeMap<String, i64>;

/// Add the counts of one baseline file's lines to `result`, per check.
fn totals(contents: &str, result: &mut Totals) -> Result<()> {
    for line in contents.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('|').map(str::trim).collect();
        if fields.len() != 4 || fields[0].is_empty() {
            bail!("Invalid baseline line: {line}");
        }
        *result.entry(fields[0].to_string()).or_insert(0) += fields[3].parse::<i64>()?;
    }
    Ok(())
}

/// What the ratchet reports: lines for stdout (new checks), lines for stderr (increases).
#[derive(Debug, Default, PartialEq, Eq)]
struct Verdict {
    new_checks: Vec<String>,
    increased: Vec<String>,
}

/// Compare the current totals with the parent's, in check-name order.
fn compare(previous: &Totals, current: &Totals) -> Verdict {
    let mut verdict = Verdict::default();
    for (check, now) in current {
        match previous.get(check) {
            None => verdict.new_checks.push(format!("{check}: a new check, {now} in its first baseline")),
            Some(before) if now > before => verdict.increased.push(format!("{check}: {before} -> {now} (increased)")),
            Some(_) => {}
        }
    }
    verdict
}

fn git(args: &[&str]) -> Result<String> {
    let out = std::process::Command::new("git").args(args).output()?;
    if !out.status.success() {
        bail!("git {} failed: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(String::from_utf8(out.stdout)?)
}

pub fn main(_args: &[String]) -> Result<i32> {
    let has_parent = std::process::Command::new("git").args(["rev-parse", "--verify", "HEAD~1"]).output()?.status.success();
    if !has_parent {
        println!("Skipping architecture baseline ratchet: no parent.");
        return Ok(0);
    }
    let listing = git(&["ls-tree", "--name-only", "HEAD~1", "--", &format!("{DIRECTORY}/")])?;
    let parent_files: Vec<&str> = if listing.trim().is_empty() { Vec::new() } else { listing.lines().filter(|n| n.ends_with(".txt")).collect() };
    if parent_files.is_empty() {
        println!("Skipping architecture baseline ratchet: no parent baseline.");
        return Ok(0);
    }
    let mut previous = Totals::new();
    let mut current = Totals::new();
    for name in parent_files {
        totals(&git(&["show", &format!("HEAD~1:{name}")])?, &mut previous)?;
    }
    for entry in std::fs::read_dir(Path::new(DIRECTORY))? {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == "txt") {
            totals(&std::fs::read_to_string(path)?, &mut current)?;
        }
    }
    let verdict = compare(&previous, &current);
    for line in &verdict.new_checks {
        println!("{line}");
    }
    for line in &verdict.increased {
        eprintln!("{line}");
    }
    if !verdict.increased.is_empty() {
        return Ok(1);
    }
    println!("Architecture baseline totals did not increase.");
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summed(contents: &[&str]) -> Result<Totals> {
        let mut result = Totals::new();
        for c in contents {
            totals(c, &mut result)?;
        }
        Ok(result)
    }

    #[test]
    fn sums_counts_per_check_across_files_and_skips_blank_lines() {
        let got = summed(&["T1 | a | b | 2\n\nT2|x|y|5\n", "T1 | c | d | 3\n"]).unwrap();
        assert_eq!(got, Totals::from([("T1".to_string(), 5), ("T2".to_string(), 5)]));
    }

    #[test]
    fn rejects_malformed_lines() {
        assert!(summed(&["T1 | a | 2"]).unwrap_err().to_string().contains("Invalid baseline line: T1 | a | 2"));
        assert!(summed(&[" | a | b | 2"]).is_err());
        assert!(summed(&["T1 | a | b | many"]).is_err());
    }

    #[test]
    fn reports_new_checks_and_increases_in_name_order() {
        let previous = Totals::from([("T1".to_string(), 3), ("T2".to_string(), 4), ("T4".to_string(), 1)]);
        let current = Totals::from([("T1".to_string(), 5), ("T2".to_string(), 4), ("T3".to_string(), 2), ("T4".to_string(), 0)]);
        assert_eq!(
            compare(&previous, &current),
            Verdict { new_checks: vec!["T3: a new check, 2 in its first baseline".into()], increased: vec!["T1: 3 -> 5 (increased)".into()] }
        );
    }

    #[test]
    fn a_shrinking_or_equal_baseline_passes() {
        let previous = Totals::from([("T1".to_string(), 3)]);
        assert_eq!(compare(&previous, &Totals::from([("T1".to_string(), 3)])), Verdict::default());
        assert_eq!(compare(&previous, &Totals::new()), Verdict::default());
    }
}
