//! Flashboard's design tooling: `compare`, `extract` and `manifest` (see each module).

mod compare;
mod extract;
mod json;
mod manifest;
mod pil;
mod pyhtml;
mod pytext;

use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: design-tools compare <design-dir> <capture-dir> <out-dir>
       design-tools extract src|jsx <saved-result> <out-dir>
       design-tools manifest <frames.txt> <jsx-dir>";

fn run(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let path = |i: usize| PathBuf::from(&args[i]);
    match (args.first().map(String::as_str), args.len()) {
        (Some("compare"), 4) => compare::run(&path(1), &path(2), &path(3)),
        (Some("extract"), 4) => extract::run(&args[1], &path(2), &path(3)),
        (Some("manifest"), 3) => manifest::run(&path(1), &path(2)),
        _ => Err(USAGE.into()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
