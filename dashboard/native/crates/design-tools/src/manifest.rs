//! `manifest <frames.txt> <jsx-dir>`: builds frames.json (on stdout), which canvas element each `design/frames.txt`
//! line is drawn from.
//!
//! A frame is found by what it draws: the component (`ChatFluid`, `ChatStates`, `SettingsV3`, `Kb*`), its `screen`,
//! theme and size, as the frames.txt options name them. Lines with no match are listed on stderr (frames drawn as
//! raw JSX are added by hand in `raw.json`).

use crate::json::Json;
use crate::pyhtml;
use crate::pytext;
use regex::Regex;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// `--chat <scenario>` to the screen (or `a|b` screens) it draws.
const CHAT: [(&str, &str); 14] = [
    ("drag-over", "dragover"), ("attach-refused", "attacherr"), ("approval-edit", "approvaledit"),
    ("approval-long", "approvallong"), ("question", "elicit"), ("streaming", "working"), ("streaming-no-3d", "working"),
    ("many-sessions", "manysessions"), ("many-sessions-drawer", "manysessions"), ("mcp-signin", "mcp-login"),
    ("turns-hover", "turns"), ("turns-open", "turns"), ("turns-sheet", "turns"), ("usage-sheet", "usage|railoverlay"),
];

/// `--chat <scenario>` to the outline the frame must have.
const OUTLINE: [(&str, &str); 4] = [("turns", "rail"), ("turns-hover", "open"), ("turns-open", "open"), ("turns-sheet", "open")];

const FLUID: [&str; 9] = ["conversation", "long", "sessions", "usage", "approval", "attach", "working", "empty", "turns"];

const ALSO_KNOWN: [&str; 18] = [
    "failed", "stopped", "noroute", "limit", "senderror", "queued", "dragover", "attacherr", "approvaledit", "approvallong", "team",
    "elicit", "rich", "loading", "railoverlay", "pickers", "manysessions", "rtl",
];

const RAW_FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/design-render/raw.json");

fn lookup<'a>(table: &'a [(&str, &str)], key: &str) -> Option<&'a str> {
    table.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

fn screens_of(chat: &str) -> &str {
    lookup(&CHAT, chat).unwrap_or(chat)
}

/// A `frames.txt` option: `--flag` alone, or `--name value`.
#[derive(Clone, Debug, PartialEq)]
enum Opt {
    Flag,
    Value(String),
}

type Opts = HashMap<String, Opt>;

fn parse(opts: &str) -> Opts {
    let toks: Vec<&str> = opts.split_whitespace().collect();
    let mut d = Opts::new();
    for (i, t) in toks.iter().enumerate() {
        if let Some(name) = t.strip_prefix("--") {
            let opt = match toks.get(i + 1) {
                Some(next) if !next.starts_with("--") => Opt::Value(next.to_string()),
                _ => Opt::Flag,
            };
            d.insert(name.to_string(), opt);
        }
    }
    d
}

fn text<'a>(o: &'a Opts, key: &str) -> Option<&'a str> {
    match o.get(key) {
        Some(Opt::Value(v)) => Some(v),
        _ => None,
    }
}

/// One component drawn on the canvas, as its `<div data-element-id ...>` wrapper and tag say.
struct Item {
    container: String,
    id: String,
    name: String,
    comp: String,
    props: HashMap<String, String>,
}

fn catalog(jsx_dir: &Path) -> Result<Vec<Item>> {
    let wrapper = Regex::new(r#"(?s)<div data-element-id="([^"]+)" data-lg-name="([^"]*)" style=\{\{([^<]*?)\}\}>\s*<(\w+) ([^>]*?)/>"#)?;
    let prop = Regex::new(r#"(\w+)=(?:"([^"]*)"|\{([^}]*)\})"#)?;
    let mut items = Vec::new();
    for file in pytext::glob_ext(jsx_dir, "jsx")? {
        let container = pytext::stem(&file);
        let body = pytext::read_text(&file)?;
        for m in wrapper.captures_iter(&body) {
            let props = prop
                .captures_iter(&m[5])
                .map(|p| {
                    let quoted = p.get(2).map_or("", |x| x.as_str());
                    let braced = p.get(3).map_or("", |x| x.as_str());
                    (p[1].to_string(), if quoted.is_empty() { braced } else { quoted }.to_string())
                })
                .collect();
            items.push(Item { container: container.clone(), id: m[1].to_string(), name: pyhtml::unescape(&m[2]), comp: m[4].to_string(), props });
        }
    }
    Ok(items)
}

fn parse_size(size: &str) -> Result<(i64, i64)> {
    let nums: std::result::Result<Vec<i64>, _> = size.split('x').map(|v| pytext::strip(v).parse::<i64>()).collect();
    match nums.map_err(|_| format!("bad --size {size:?}"))?[..] {
        [w, h] => Ok((w, h)),
        _ => Err(format!("bad --size {size:?}").into()),
    }
}

fn prop<'a>(item: &'a Item, key: &str) -> Option<&'a str> {
    item.props.get(key).map(String::as_str)
}

fn find<'a>(items: &'a [Item], o: &Opts) -> Result<Option<&'a Item>> {
    let theme = text(o, "theme").unwrap_or("light");
    let w = o.get("size").map(|s| parse_size(if let Opt::Value(v) = s { v } else { "" })).transpose()?.map(|(w, _)| w);
    let wanted = w.map_or_else(|| "None".to_string(), |w| w.to_string());
    if o.contains_key("zoom") {
        return Ok(items.iter().find(|i| i.name.starts_with("Zoom 200%") && i.name.contains(&wanted)));
    }
    if let Some(chat) = text(o, "chat") {
        let screens: Vec<&str> = screens_of(chat).split('|').collect();
        let want = lookup(&OUTLINE, chat);
        let found = items.iter().find(|it| {
            if !matches!(it.comp.as_str(), "ChatFluid" | "ChatStates") || prop(it, "theme") != Some(theme) {
                return false;
            }
            if !prop(it, "screen").is_some_and(|s| screens.contains(&s)) {
                return false;
            }
            if w.is_some_and(|w| w != 0) && prop(it, "width") != Some(wanted.as_str()) {
                return false;
            }
            if want.is_some() && prop(it, "outline") != want {
                return false;
            }
            if chat == "turns-hover" && prop(it, "hover") != Some("2") {
                return false;
            }
            !(chat == "streaming-no-3d" && prop(it, "gl").is_some_and(|gl| gl != "off"))
        });
        return Ok(found);
    }
    let Some(settings) = text(o, "settings") else { return Ok(None) };
    let settings = if settings == "mcp-signin" { "mcp-login" } else { settings };
    if settings.starts_with("providers-card") || settings.contains("setup") {
        return Ok(None);
    }
    let screen = settings.replace("permissions", "perms");
    Ok(items.iter().find(|it| {
        it.comp == "SettingsV3"
            && prop(it, "theme") == Some(theme)
            && prop(it, "screen") == Some(screen.as_str())
            && (w.is_none_or(|w| w == 0) || prop(it, "width") == Some(wanted.as_str()))
    }))
}

/// A size the canvas never drew: the same component at the asked size, in a wrapper like the canvas's.
fn synth(name: &str, o: &Opts) -> Result<Json> {
    let chat = text(o, "chat").unwrap_or("");
    let screen = screens_of(chat).split('|').next().unwrap_or("");
    let comp = if FLUID.contains(&screen) { "ChatFluid" } else { "ChatStates" };
    let (w, h) = parse_size(text(o, "size").unwrap_or(""))?;
    let extra = lookup(&OUTLINE, chat).map_or(String::new(), |outline| format!(" outline=\"{outline}\""));
    let jsx = format!("<{comp} theme=\"{}\" width={{{w}}} height={{{h}}} screen=\"{screen}\"{extra} />", text(o, "theme").unwrap_or("light"));
    Ok(Json::obj(vec![("name", Json::str(name)), ("synth", Json::Str(jsx)), ("w", Json::int(w)), ("h", Json::int(h))]))
}

fn is_known(screen: &str) -> bool {
    FLUID.contains(&screen) || ALSO_KNOWN.contains(&screen)
}

/// The manifest entries and the names of the lines nothing matched.
fn build(frames: &str, items: &[Item]) -> Result<(Vec<Json>, Vec<String>)> {
    let (mut out, mut miss) = (Vec::new(), Vec::new());
    for line in frames.split('\n') {
        let Some((name, opts)) = line.split_once('|').filter(|_| !line.starts_with('#')) else { continue };
        let (name, o) = (pytext::strip(name), parse(pytext::strip(opts)));
        let item = find(items, &o)?;
        let drawable = o.contains_key("chat") && o.contains_key("size") && is_known(screens_of(text(&o, "chat").unwrap_or("")).split('|').next().unwrap_or(""));
        match item {
            None if drawable => out.push(synth(name, &o)?),
            Some(it) => out.push(Json::obj(vec![("name", Json::str(name)), ("container", Json::str(&it.container)), ("id", Json::str(&it.id))])),
            None => miss.push(name.to_string()),
        }
    }
    Ok((out, miss))
}

fn name_of(entry: &Json) -> Result<&str> {
    match entry.get("name") {
        Some(Json::Str(s)) => Ok(s),
        _ => Err("an entry of raw.json has no name".into()),
    }
}

/// Adds the hand-written entries of `raw.json` whose names the matched frames do not already have.
fn add_raw(out: &mut Vec<Json>, raw: &Path) -> Result<()> {
    if !raw.exists() {
        return Ok(());
    }
    let parsed: Json = serde_json::from_str(&std::fs::read_to_string(raw)?)?;
    let Json::Arr(entries) = parsed else { return Err("raw.json is not a list".into()) };
    let have: Vec<String> = out.iter().map(|e| name_of(e).map(str::to_string)).collect::<Result<_>>()?;
    for e in entries {
        let name = name_of(&e)?;
        if !have.iter().any(|h| h == name) {
            out.push(e);
        }
    }
    Ok(())
}

/// Runs `manifest <frames.txt> <jsx-dir>`.
pub fn run(frames_txt: &Path, jsx_dir: &Path) -> Result<()> {
    let items = catalog(jsx_dir)?;
    let (mut out, miss) = build(&pytext::read_text(frames_txt)?, &items)?;
    add_raw(&mut out, &PathBuf::from(RAW_FILE))?;
    print!("{}", Json::Arr(out).dumps());
    eprintln!("no canvas element for: {}", miss.join(", "));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(comp: &str, id: &str, props: &[(&str, &str)]) -> Item {
        Item {
            container: "c1".into(),
            id: id.into(),
            name: format!("name {id}"),
            comp: comp.into(),
            props: props.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        }
    }

    #[test]
    fn options_take_the_next_word_unless_it_is_a_flag() {
        let o = parse("--sample --theme dark --chat turns-open --size 800x600");
        assert_eq!(o["sample"], Opt::Flag);
        assert_eq!(text(&o, "theme"), Some("dark"));
        assert_eq!(parse_size("800x600").unwrap(), (800, 600));
        assert!(parse_size("800").is_err());
    }

    #[test]
    fn chat_frames_match_on_screen_theme_width_and_outline() {
        let items = [
            item("ChatFluid", "a", &[("theme", "dark"), ("screen", "turns"), ("width", "800"), ("outline", "rail")]),
            item("ChatFluid", "b", &[("theme", "dark"), ("screen", "turns"), ("width", "800"), ("outline", "open")]),
        ];
        let o = parse("--theme dark --chat turns-open --size 800x600");
        assert_eq!(find(&items, &o).unwrap().map(|i| i.id.as_str()), Some("b"));
        let o = parse("--theme dark --chat turns-hover --size 800x600");
        assert!(find(&items, &o).unwrap().is_none());
    }

    #[test]
    fn settings_frames_map_names_and_skip_setup_sheets() {
        let items = [item("SettingsV3", "s", &[("theme", "light"), ("screen", "perms")])];
        assert!(find(&items, &parse("--settings permissions")).unwrap().is_some());
        assert!(find(&items, &parse("--settings providers-card-x")).unwrap().is_none());
    }

    #[test]
    fn an_unmatched_known_chat_size_gets_a_synthetic_wrapper_and_the_rest_are_listed() {
        let frames = "# c\nfoo-dark | --theme dark --chat turns-open --size 640x480\nbar | --page x\nno bar here\n";
        let (out, miss) = build(frames, &[]).unwrap();
        assert_eq!(miss, ["bar"]);
        assert_eq!(
            Json::Arr(out).dumps(),
            "[\n {\n  \"name\": \"foo-dark\",\n  \"synth\": \"<ChatFluid theme=\\\"dark\\\" width={640} height={480} screen=\\\"turns\\\" outline=\\\"open\\\" />\",\n  \"w\": 640,\n  \"h\": 480\n }\n]"
        );
    }
}
