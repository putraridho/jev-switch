//! A small stand-in for the parts of Python's `argparse` the eval tools use.

use std::collections::HashMap;

/// What an option takes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Takes {
    Flag,
    Text,
    Int,
    Repeated,
}

pub struct Opt {
    pub name: &'static str,
    pub takes: Takes,
    pub required: bool,
    pub default: Option<&'static str>,
}

impl Opt {
    pub const fn new(name: &'static str, takes: Takes) -> Opt {
        Opt { name, takes, required: false, default: None }
    }

    pub const fn required(name: &'static str, takes: Takes) -> Opt {
        Opt { name, takes, required: true, default: None }
    }

    pub const fn default(name: &'static str, takes: Takes, default: &'static str) -> Opt {
        Opt { name, takes, required: false, default: Some(default) }
    }
}

/// How parsing ended without values: a usage error (exit 2) or a help request.
pub enum Stop {
    Usage(String),
    Help,
}

#[derive(Default)]
pub struct Parsed {
    values: HashMap<&'static str, Vec<String>>,
    pub positionals: Vec<String>,
}

impl Parsed {
    pub fn text(&self, name: &str) -> Option<&str> {
        self.values.get(name).and_then(|v| v.last()).map(String::as_str)
    }

    pub fn flag(&self, name: &str) -> bool {
        self.values.contains_key(name)
    }

    pub fn many(&self, name: &str) -> &[String] {
        self.values.get(name).map_or(&[], Vec::as_slice)
    }

    pub fn int(&self, name: &str) -> Option<i64> {
        self.text(name).and_then(|t| t.trim().parse().ok())
    }
}

fn looks_negative_number(text: &str) -> bool {
    let body = text.strip_prefix('-').unwrap_or("");
    !body.is_empty() && body.chars().all(|c| c.is_ascii_digit() || c == '.') && body.chars().any(|c| c.is_ascii_digit())
}

/// Parse `args` against `positionals` (names, each required) and `opts`; options may be given
/// as `--name value`, `--name=value` or by a unique prefix.
pub fn parse(positionals: &[&str], opts: &[Opt], args: &[String]) -> Result<Parsed, Stop> {
    let mut parsed = Parsed::default();
    let mut unknown: Vec<String> = Vec::new();
    let mut iter = args.iter().peekable();
    let mut only_positional = false;
    while let Some(arg) = iter.next() {
        if only_positional || !arg.starts_with('-') || arg == "-" || looks_negative_number(arg) {
            parsed.positionals.push(arg.clone());
            continue;
        }
        if arg == "--" {
            only_positional = true;
            continue;
        }
        if arg == "-h" || arg == "--help" {
            return Err(Stop::Help);
        }
        let (given, inline) = match arg.split_once('=') {
            Some((name, value)) if name.starts_with("--") => (name, Some(value.to_string())),
            _ => (arg.as_str(), None),
        };
        let exact = opts.iter().find(|o| o.name == given);
        let matches: Vec<&Opt> = opts.iter().filter(|o| o.name.starts_with(given)).collect();
        let opt = match (exact, matches.as_slice()) {
            (Some(o), _) => o,
            (None, [one]) if given.starts_with("--") => one,
            (None, many) if many.len() > 1 && given.starts_with("--") => {
                let names: Vec<&str> = many.iter().map(|o| o.name).collect();
                return Err(Stop::Usage(format!("ambiguous option: {given} could match {}", names.join(", "))));
            }
            _ => {
                unknown.push(arg.clone());
                continue;
            }
        };
        if opt.takes == Takes::Flag {
            if inline.is_some() {
                return Err(Stop::Usage(format!("argument {}: ignored explicit argument {:?}", opt.name, inline.unwrap_or_default())));
            }
            parsed.values.entry(opt.name).or_default();
            continue;
        }
        let value = match inline {
            Some(v) => v,
            None => match iter.peek() {
                Some(next) if !next.starts_with('-') || looks_negative_number(next) || next.as_str() == "-" => iter.next().cloned().unwrap_or_default(),
                _ => return Err(Stop::Usage(format!("argument {}: expected one argument", opt.name))),
            },
        };
        if opt.takes == Takes::Int && value.trim().parse::<i64>().is_err() {
            return Err(Stop::Usage(format!("argument {}: invalid int value: '{value}'", opt.name)));
        }
        let slot = parsed.values.entry(opt.name).or_default();
        if opt.takes == Takes::Repeated {
            slot.push(value);
        } else {
            *slot = vec![value];
        }
    }
    let mut missing: Vec<String> = positionals.iter().skip(parsed.positionals.len()).map(|p| p.to_string()).collect();
    missing.extend(opts.iter().filter(|o| o.required && !parsed.values.contains_key(o.name)).map(|o| o.name.to_string()));
    if !missing.is_empty() {
        return Err(Stop::Usage(format!("the following arguments are required: {}", missing.join(", "))));
    }
    if parsed.positionals.len() > positionals.len() {
        unknown.extend(parsed.positionals.split_off(positionals.len()));
    }
    if !unknown.is_empty() {
        return Err(Stop::Usage(format!("unrecognized arguments: {}", unknown.join(" "))));
    }
    for opt in opts {
        if let Some(default) = opt.default {
            parsed.values.entry(opt.name).or_insert_with(|| vec![default.to_string()]);
        }
    }
    Ok(parsed)
}

/// Print a parse stop the way argparse does and return the exit code.
pub fn report(prog: &str, usage: &str, stop: Stop) -> i32 {
    match stop {
        Stop::Help => {
            println!("usage: {prog} {usage}");
            0
        }
        Stop::Usage(message) => {
            eprintln!("usage: {prog} {usage}\n{prog}: error: {message}");
            2
        }
    }
}
