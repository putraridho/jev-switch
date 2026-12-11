//! Compare the working tree's binaries with a revision in isolated environments.
//!
//! Run: `cargo xtask parity [rev]`

mod diff;
mod mask;
mod sandbox;

#[cfg(test)]
mod tests;

use crate::pty_ux::fakes::start_jev;
use anyhow::Result;
use sandbox::{build, export, make_bin, run_case, Case};
use std::path::{Path, PathBuf};

const USAGE: &str = "usage: parity [-h] [rev]";

const RPC: &str = concat!(
    r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"parity","version":"1"}}}"#,
    "\n",
    r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#,
    "\n"
);

/// A program to run on both sides: its label, binary name, arguments and input; `optional` ones
/// are skipped when the old revision lacks them.
struct Scenario {
    label: String,
    name: String,
    args: Vec<&'static str>,
    input: Option<&'static str>,
    optional: bool,
}

fn scenario(label: &str, name: &str, args: &[&'static str], input: Option<&'static str>, optional: bool) -> Scenario {
    Scenario { label: label.into(), name: name.into(), args: args.to_vec(), input, optional }
}

/// The scenarios: fixed ones, then `--version` of every binary the old revision has.
fn scenarios(old: &Path) -> Vec<Scenario> {
    let mut all = vec![
        scenario("help", "code", &["--help"], None, false),
        scenario("doctor", "code", &["doctor"], None, false),
        scenario("print", "code", &["-p", "hello"], None, false),
        scenario("delegate_mcp", "delegate_mcp", &[], Some(RPC), false),
        scenario("ask", "ask", &["hello"], None, false),
    ];
    let mut stems: Vec<String> = std::fs::read_dir(old.join("src").join("bin"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".rs").map(str::to_string))
        .collect();
    stems.sort();
    all.extend(stems.iter().map(|stem| scenario(&format!("version-{stem}"), stem, &["--version"], None, true)));
    all
}

/// A scratch folder removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Result<Scratch> {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
        let path = std::env::temp_dir().join(format!("jev-parity-{}-{nanos}", std::process::id()));
        std::fs::create_dir(&path)?;
        Ok(Scratch(path))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn parity(rev: &str) -> Result<i32> {
    let scratch = Scratch::new()?;
    let scratch = scratch.0.as_path();
    let root = crate::util::root();
    let old = scratch.join("old");
    std::fs::create_dir(&old)?;
    let build_home = scratch.join("build-home");
    std::fs::create_dir(&build_home)?;
    export(rev, &old, &build_home)?;
    println!("parity: building {rev}");
    build(&old)?;
    println!("parity: building working tree");
    build(&root)?;
    let fake_bin = scratch.join("bin");
    make_bin(&fake_bin)?;
    let jev = start_jev()?;
    let url = jev.url();
    let mut differences = Vec::new();
    for (index, case) in scenarios(&old).iter().enumerate() {
        let run = |source: &Path, tag: &str| {
            let directory = scratch.join(format!("{index}-{tag}"));
            let binary = source.join("target").join("debug").join(&case.name);
            run_case(&Case { binary: &binary, args: &case.args, input: case.input, directory: &directory, fake_bin: &fake_bin, url: &url, source, scratch })
        };
        let (old_code, before) = run(&old, "old")?;
        if case.optional && old_code != 0 {
            continue;
        }
        let (_, after) = run(&root, "new")?;
        differences.extend(mask::compare(&case.label, &before, &after));
    }
    if !differences.is_empty() {
        differences.iter().for_each(|difference| print!("{difference}"));
        return Ok(1);
    }
    println!("parity: no differences");
    Ok(0)
}

/// Run `cargo xtask parity`.
pub fn main(args: &[String]) -> Result<i32> {
    let mut rev = None;
    for arg in args {
        match arg.as_str() {
            "-h" | "--help" => {
                println!("{USAGE}\n\nCompare the working tree's binaries with a revision in isolated environments.");
                return Ok(0);
            }
            other if !other.starts_with('-') && rev.is_none() => rev = Some(other),
            other => {
                eprintln!("{USAGE}\nparity: error: unrecognized arguments: {other}");
                return Ok(2);
            }
        }
    }
    match parity(rev.unwrap_or("ddd-start")) {
        Ok(code) => Ok(code),
        Err(error) => {
            eprintln!("parity: {error}");
            Ok(1)
        }
    }
}
