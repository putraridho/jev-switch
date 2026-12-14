//! CLI option parsing and live application ports for Turnout.

use turnout_conversation::application::ConversationSource;
use turnout_details::application::DetailsSource;
use turnout_kit::ThemeMode;
use turnout_sessions::application::SessionsSource;

use crate::domain::{parse_size, ScreenSlug, DEFAULT_SIZE};

/// Usage summary printed on `--help` or invalid CLI flags.
pub const USAGE: &str = "usage: turnout [--theme dark|light|system] [--screen <slug>] [--size <w>x<h>] [--check-text] [--capture <out.png>] [--capture-all <frames.txt> <out-dir>]";

/// Parsed command-line arguments for `turnout`.
#[derive(Clone, Debug, PartialEq)]
pub struct LaunchOptions {
    /// Initial theme mode.
    pub mode: ThemeMode,
    /// Optional design screen fixture (`None` launches live mode).
    pub screen: Option<ScreenSlug>,
    /// Initial window size in logical pixels.
    pub size: Option<(f32, f32)>,
    /// Runs the headless bundled-font rasterization check and exits.
    pub check_text: bool,
    /// Captures the opened screen to a single PNG path and exits (requires `--features capture`).
    pub capture: Option<String>,
    /// Captures every frame in `(frames.txt, out_dir)` and exits (requires `--features capture`).
    pub capture_all: Option<(String, String)>,
}

impl Default for LaunchOptions {
    fn default() -> Self {
        Self {
            mode: ThemeMode::Dark,
            screen: None,
            size: None,
            check_text: false,
            capture: None,
            capture_all: None,
        }
    }
}

impl LaunchOptions {
    /// Effective initial window dimensions.
    pub fn initial_size(&self) -> (f32, f32) {
        self.size
            .or_else(|| self.screen.map(ScreenSlug::default_size))
            .unwrap_or(DEFAULT_SIZE)
    }
}

/// Pure command-line parser over `args` (excluding `argv[0]`).
pub fn parse_cli_args(args: &[String]) -> Result<LaunchOptions, String> {
    let mut opts = LaunchOptions::default();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--check-text" => {
                opts.check_text = true;
                i += 1;
            }
            "--help" | "-h" => return Err(USAGE.to_owned()),
            "--theme" => {
                let val = args.get(i + 1).ok_or_else(|| "--theme needs dark|light|system".to_owned())?;
                opts.mode = ThemeMode::parse(val).ok_or_else(|| format!("invalid theme '{val}'"))?;
                i += 2;
            }
            "--screen" => {
                let val = args.get(i + 1).ok_or_else(|| "--screen needs a slug".to_owned())?;
                opts.screen = Some(ScreenSlug::parse(val).ok_or_else(|| format!("unknown screen '{val}'"))?);
                i += 2;
            }
            "--size" => {
                let val = args.get(i + 1).ok_or_else(|| "--size needs <w>x<h>".to_owned())?;
                opts.size = Some(parse_size(val).ok_or_else(|| format!("invalid size '{val}'"))?);
                i += 2;
            }
            "--capture" => {
                let val = args.get(i + 1).ok_or_else(|| "--capture needs an output PNG path".to_owned())?;
                opts.capture = Some(val.clone());
                i += 2;
            }
            "--capture-all" => {
                let manifest = args.get(i + 1).ok_or_else(|| "--capture-all needs <frames.txt> <out-dir>".to_owned())?;
                let out_dir = args.get(i + 2).ok_or_else(|| "--capture-all needs <out-dir>".to_owned())?;
                opts.capture_all = Some((manifest.clone(), out_dir.clone()));
                i += 3;
            }
            other => return Err(format!("unknown argument '{other}'\n{USAGE}")),
        }
    }
    Ok(opts)
}

/// Live ports injected into the Turnout shell when running without `--screen`.
pub struct LiveServices {
    /// Sessions sidebar reader.
    pub sessions: Box<dyn SessionsSource>,
    /// Center conversation + composer reader.
    pub conversation: Box<dyn ConversationSource>,
    /// Right details sidebar reader.
    pub details: Box<dyn DetailsSource>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_screen_size_and_capture_flags() {
        let args: Vec<String> = ["--screen", "working", "--size", "1440x900", "--capture", "/tmp/x.png"]
            .into_iter()
            .map(String::from)
            .collect();
        let got = parse_cli_args(&args).unwrap();
        assert_eq!(got.screen, Some(ScreenSlug::Working));
        assert_eq!(got.initial_size(), (1440.0, 900.0));
        assert_eq!(got.capture.as_deref(), Some("/tmp/x.png"));
    }

    #[test]
    fn defaults_to_narrow_size_when_narrow_screen_selected() {
        let args: Vec<String> = ["--screen", "narrow"].into_iter().map(String::from).collect();
        let got = parse_cli_args(&args).unwrap();
        assert_eq!(got.initial_size(), (720.0, 900.0));
    }
}
