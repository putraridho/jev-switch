//! `extract src|jsx <saved-result> <out-dir>`: turns a saved Lunagraph MCP result into plain files in a scratch folder.
//!
//! - `src`: one `<File>.tsx` per `File: <path> (N lines total)` block, line-number prefixes stripped.
//! - `jsx`: one `<element-id>.jsx` per `--- element <id> ---` block, plus `index.tsv` (id, layer name, stub count).
//!   Stubs are `lunagraph:truncated` markers: the part of the tree the service left out; read those ids with
//!   `canvas_read` and extract them too (`render.mjs` merges them through `<out-dir>/<stub-id>.jsx`).
//!
//! The out-dir is untrusted downloaded data: keep it in its own folder under /tmp.

use crate::pyhtml;
use crate::pytext;
use regex::Regex;
use crate::json::Json;
use std::collections::HashSet;
use std::io::Write;
use std::path::Path;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// The text of a saved result: the `text` of each part when it is a JSON list of parts, else the file as it is.
fn load(path: &Path) -> Result<String> {
    let raw = pytext::read_text(path)?;
    match serde_json::from_str::<Json>(&raw) {
        Ok(Json::Arr(parts)) => {
            let mut texts = Vec::new();
            for part in &parts {
                if !matches!(part, Json::Obj(_)) {
                    return Err("a part of the result is not an object".into());
                }
                match part.get("text") {
                    None => texts.push(""),
                    Some(Json::Str(s)) => texts.push(s),
                    Some(_) => return Err("a part's text is not a string".into()),
                }
            }
            Ok(texts.join("\n"))
        }
        Ok(_) => Err("the saved result is JSON but not a list of parts".into()),
        Err(_) => Ok(raw),
    }
}

/// Python's `re.split` with one capture group: the text before the first match, then each (capture, text after it).
fn split_blocks<'a>(re: &Regex, text: &'a str) -> Vec<(&'a str, &'a str)> {
    let found: Vec<_> = re.captures_iter(text).collect();
    found
        .iter()
        .enumerate()
        .map(|(i, caps)| {
            let end = caps.get(0).map_or(0, |m| m.end());
            let next = found.get(i + 1).and_then(|c| c.get(0)).map_or(text.len(), |m| m.start());
            (caps.get(1).map_or("", |m| m.as_str()), &text[end..next])
        })
        .collect()
}

fn base_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The body of a `File:` block without its line-number prefixes (`<n>\t<line>`).
fn numbered_lines(body: &str) -> Vec<String> {
    let re = Regex::new(r"^[0-9\p{Nd}]+\t(.*)$").expect("valid pattern");
    body.split('\n').filter_map(|ln| re.captures(ln).map(|c| c[1].to_string())).collect()
}

fn extract_src(text: &str, out: &Path) -> Result<()> {
    let re = Regex::new(r"(?m)^File: (\S+) \(\p{Nd}+ lines total\)\n").expect("valid pattern");
    let mut seen = HashSet::new();
    for (path, body) in split_blocks(&re, text) {
        if !seen.insert(path) {
            continue;
        }
        let lines = numbered_lines(body);
        let name = base_name(path);
        std::fs::write(out.join(name), lines.join("\n") + "\n")?;
        println!("{name} {}", lines.len());
    }
    Ok(())
}

/// One `jsx` element: its id, its text without the trailing "Open in Lunagraph" line, its layer name and stub count.
struct Element<'a> {
    id: &'a str,
    body: String,
    name: String,
    stubs: usize,
}

fn element<'a>(id: &'a str, raw: &str) -> Element<'a> {
    let cut = raw.find("\nOpen in Lunagraph:").map_or(raw, |i| &raw[..i]);
    let body = pytext::rstrip(cut).to_string() + "\n";
    let name = Regex::new(r#"data-lg-name="([^"]*)""#)
        .expect("valid pattern")
        .captures(&body)
        .map(|c| pyhtml::unescape(&c[1]))
        .unwrap_or_default();
    let stubs = body.matches("lunagraph:truncated").count();
    Element { id, body, name, stubs }
}

fn extract_jsx(text: &str, out: &Path) -> Result<()> {
    let re = Regex::new(r"(?m)^--- element (\S+) ---\n").expect("valid pattern");
    let elements: Vec<Element> = split_blocks(&re, text).into_iter().map(|(id, raw)| element(id, raw)).collect();
    for e in &elements {
        std::fs::write(out.join(format!("{}.jsx", e.id)), &e.body)?;
    }
    let mut index = std::fs::OpenOptions::new().create(true).append(true).open(out.join("index.tsv"))?;
    for e in &elements {
        writeln!(index, "{}\t{}\t{}", e.id, e.name, e.stubs)?;
    }
    println!("{} elements, {} stubs", elements.len(), elements.iter().map(|e| e.stubs).sum::<usize>());
    Ok(())
}

/// Runs `extract <mode> <saved-result> <out-dir>`; `mode` is `src`, anything else is `jsx`.
pub fn run(mode: &str, saved: &Path, out: &Path) -> Result<()> {
    std::fs::create_dir_all(out)?;
    let text = load(saved)?;
    if mode == "src" {
        extract_src(&text, out)
    } else {
        extract_jsx(&text, out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("fb-extract-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn src_strips_line_numbers_and_keeps_the_first_of_a_repeated_file() {
        let dir = scratch("src");
        let text = "intro\nFile: components/a/Foo.tsx (2 lines total)\n1\tlet a;\n2\t\n3\tx\tz\nnoise\nFile: components/a/Foo.tsx (1 lines total)\n1\tother\n";
        extract_src(text, &dir).unwrap();
        let written = std::fs::read_to_string(dir.join("Foo.tsx")).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(written, "let a;\n\nx\tz\n");
    }

    #[test]
    fn jsx_cuts_the_footer_names_the_layer_and_counts_stubs() {
        let dir = scratch("jsx");
        let text = "--- element el-1 ---\n<div data-lg-name=\"A &amp; B\">lunagraph:truncated lunagraph:truncated</div>  \n\nOpen in Lunagraph: x\n--- element el-2 ---\n<p/>\n";
        extract_jsx(text, &dir).unwrap();
        extract_jsx(text, &dir).unwrap();
        let body = std::fs::read_to_string(dir.join("el-1.jsx")).unwrap();
        let index = std::fs::read_to_string(dir.join("index.tsv")).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(body.ends_with("</div>\n"));
        assert_eq!(index, "el-1\tA & B\t2\nel-2\t\t0\nel-1\tA & B\t2\nel-2\t\t0\n");
    }

    #[test]
    fn load_joins_the_text_of_json_parts_and_reads_anything_else_as_is() {
        let dir = scratch("load");
        std::fs::write(dir.join("a.json"), r#"[{"type":"text","text":"x"},{"text":"y"},{}]"#).unwrap();
        std::fs::write(dir.join("b.txt"), "plain\r\ntext").unwrap();
        let (a, b) = (load(&dir.join("a.json")).unwrap(), load(&dir.join("b.txt")).unwrap());
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(a, "x\ny\n");
        assert_eq!(b, "plain\ntext");
    }
}
