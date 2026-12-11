//! Python's `json.dumps` with insertion-ordered objects (`serde_json` sorts keys).

use serde_json::Value;

/// A JSON value whose objects keep the order their keys were added in.
#[derive(Clone, Debug)]
pub enum J {
    Null,
    Bool(bool),
    Int(i64),
    Num(String),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
}

impl J {
    pub fn obj(fields: Vec<(&str, J)>) -> J {
        J::Obj(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    pub fn str(text: &str) -> J {
        J::Str(text.to_string())
    }

    pub fn strs<S: AsRef<str>>(items: &[S]) -> J {
        J::Arr(items.iter().map(|s| J::str(s.as_ref())).collect())
    }

    pub fn opt_str(text: &Option<String>) -> J {
        text.as_deref().map_or(J::Null, J::str)
    }

    /// Convert a parsed value; its objects come out in `serde_json`'s (sorted) key order.
    pub fn from_value(v: &Value) -> J {
        match v {
            Value::Null => J::Null,
            Value::Bool(b) => J::Bool(*b),
            Value::Number(n) => J::Num(n.to_string()),
            Value::String(s) => J::Str(s.clone()),
            Value::Array(a) => J::Arr(a.iter().map(J::from_value).collect()),
            Value::Object(m) => J::Obj(m.iter().map(|(k, v)| (k.clone(), J::from_value(v))).collect()),
        }
    }
}

fn escape(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            ' '..='~' => out.push(c),
            _ => {
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
        }
    }
    out.push('"');
}

fn write(j: &J, indent: Option<usize>, level: usize, out: &mut String) {
    match j {
        J::Null => out.push_str("null"),
        J::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        J::Int(i) => out.push_str(&i.to_string()),
        J::Num(n) => out.push_str(n),
        J::Str(s) => escape(s, out),
        J::Arr(items) if items.is_empty() => out.push_str("[]"),
        J::Obj(items) if items.is_empty() => out.push_str("{}"),
        J::Arr(items) => {
            let parts: Vec<String> = items
                .iter()
                .map(|item| {
                    let mut s = String::new();
                    write(item, indent, level + 1, &mut s);
                    s
                })
                .collect();
            join(&parts, ("[", "]"), indent, level, out);
        }
        J::Obj(items) => {
            let parts: Vec<String> = items
                .iter()
                .map(|(k, v)| {
                    let mut s = String::new();
                    escape(k, &mut s);
                    s.push_str(": ");
                    write(v, indent, level + 1, &mut s);
                    s
                })
                .collect();
            join(&parts, ("{", "}"), indent, level, out);
        }
    }
}

fn join(parts: &[String], brackets: (&str, &str), indent: Option<usize>, level: usize, out: &mut String) {
    out.push_str(brackets.0);
    match indent {
        Some(width) => {
            let inner = " ".repeat(width * (level + 1));
            out.push('\n');
            out.push_str(&inner);
            out.push_str(&parts.join(&format!(",\n{inner}")));
            out.push('\n');
            out.push_str(&" ".repeat(width * level));
        }
        None => out.push_str(&parts.join(", ")),
    }
    out.push_str(brackets.1);
}

/// `json.dumps(j)` (`indent` None) or `json.dumps(j, indent=n)`, with `ensure_ascii`.
pub fn dumps(j: &J, indent: Option<usize>) -> String {
    let mut out = String::new();
    write(j, indent, 0, &mut out);
    out
}
