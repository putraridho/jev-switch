//! Python's `html.unescape`, for the entities the canvas writes into its layer names.

use regex::{Captures, Regex};
use std::sync::OnceLock;

/// The Latin-1 entity names for U+00A0 to U+00FF, in order.
const LATIN1: [&str; 96] = [
    "nbsp", "iexcl", "cent", "pound", "curren", "yen", "brvbar", "sect", "uml", "copy", "ordf", "laquo", "not", "shy", "reg", "macr",
    "deg", "plusmn", "sup2", "sup3", "acute", "micro", "para", "middot", "cedil", "sup1", "ordm", "raquo", "frac14", "frac12",
    "frac34", "iquest", "Agrave", "Aacute", "Acirc", "Atilde", "Auml", "Aring", "AElig", "Ccedil", "Egrave", "Eacute", "Ecirc",
    "Euml", "Igrave", "Iacute", "Icirc", "Iuml", "ETH", "Ntilde", "Ograve", "Oacute", "Ocirc", "Otilde", "Ouml", "times", "Oslash",
    "Ugrave", "Uacute", "Ucirc", "Uuml", "Yacute", "THORN", "szlig", "agrave", "aacute", "acirc", "atilde", "auml", "aring",
    "aelig", "ccedil", "egrave", "eacute", "ecirc", "euml", "igrave", "iacute", "icirc", "iuml", "eth", "ntilde", "ograve", "oacute",
    "ocirc", "otilde", "ouml", "divide", "oslash", "ugrave", "uacute", "ucirc", "uuml", "yacute", "thorn", "yuml",
];

/// Names that also work without the closing semicolon, besides the Latin-1 ones.
const LEGACY: [(&str, char); 10] = [
    ("amp", '&'), ("AMP", '&'), ("lt", '<'), ("LT", '<'), ("gt", '>'), ("GT", '>'), ("quot", '"'), ("QUOT", '"'), ("COPY", '\u{a9}'),
    ("REG", '\u{ae}'),
];

/// Names that need the semicolon.
const SEMICOLON: [(&str, char); 16] = [
    ("apos", '\''), ("hellip", '\u{2026}'), ("mdash", '\u{2014}'), ("ndash", '\u{2013}'), ("lsquo", '\u{2018}'), ("rsquo", '\u{2019}'),
    ("ldquo", '\u{201c}'), ("rdquo", '\u{201d}'), ("bull", '\u{2022}'), ("larr", '\u{2190}'), ("uarr", '\u{2191}'), ("rarr", '\u{2192}'),
    ("darr", '\u{2193}'), ("harr", '\u{2194}'), ("trade", '\u{2122}'), ("euro", '\u{20ac}'),
];

const CP1252: [char; 32] = [
    '\u{20ac}', '\u{81}', '\u{201a}', '\u{192}', '\u{201e}', '\u{2026}', '\u{2020}', '\u{2021}', '\u{2c6}', '\u{2030}', '\u{160}',
    '\u{2039}', '\u{152}', '\u{8d}', '\u{17d}', '\u{8f}', '\u{90}', '\u{2018}', '\u{2019}', '\u{201c}', '\u{201d}', '\u{2022}',
    '\u{2013}', '\u{2014}', '\u{2dc}', '\u{2122}', '\u{161}', '\u{203a}', '\u{153}', '\u{9d}', '\u{17e}', '\u{178}',
];

/// A named entity as Python's `html5` table has it: `key` is the name, with its `;` when written with one.
fn named(key: &str) -> Option<char> {
    let (name, closed) = match key.strip_suffix(';') {
        Some(n) => (n, true),
        None => (key, false),
    };
    let legacy = LATIN1
        .iter()
        .position(|n| *n == name)
        .map(|i| char::from_u32(0xa0 + i as u32).unwrap_or('\u{fffd}'))
        .or_else(|| LEGACY.iter().find(|(n, _)| *n == name).map(|(_, c)| *c));
    if closed {
        legacy.or_else(|| SEMICOLON.iter().find(|(n, _)| *n == name).map(|(_, c)| *c))
    } else {
        legacy
    }
}

fn invalid_codepoint(n: u32) -> bool {
    matches!(n, 0x1..=0x8 | 0xb | 0xe..=0x1f | 0x7f..=0x9f | 0xfdd0..=0xfdef) || ((n & 0xfffe) == 0xfffe && n <= 0x10ffff)
}

fn numeric(digits: &str, radix: u32) -> String {
    let n = u64::from_str_radix(digits, radix).unwrap_or(u64::MAX);
    let n = n.min(u64::from(u32::MAX)) as u32;
    if n == 0 {
        return "\u{fffd}".into();
    }
    if n == 0x0d {
        return "\r".into();
    }
    if (0x80..=0x9f).contains(&n) {
        return CP1252[(n - 0x80) as usize].to_string();
    }
    if (0xd800..=0xdfff).contains(&n) || n > 0x10ffff {
        return "\u{fffd}".into();
    }
    if invalid_codepoint(n) {
        return String::new();
    }
    char::from_u32(n).map(String::from).unwrap_or_default()
}

fn replace(caps: &Captures) -> String {
    let s = &caps[1];
    if let Some(rest) = s.strip_prefix('#') {
        let rest = rest.trim_end_matches(';');
        return match rest.strip_prefix(['x', 'X']) {
            Some(hex) => numeric(hex, 16),
            None => numeric(rest, 10),
        };
    }
    if let Some(c) = named(s) {
        return c.to_string();
    }
    let ends: Vec<usize> = s.char_indices().map(|(i, _)| i).collect();
    for x in (2..ends.len()).rev() {
        if let Some(c) = named(&s[..ends[x]]) {
            return format!("{c}{}", &s[ends[x]..]);
        }
    }
    format!("&{s}")
}

/// Replaces character references in `s` the way Python does (the named table covers the common entities).
pub fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"&(#[0-9]+;?|#[xX][0-9a-fA-F]+;?|[^\t\n\x0c <&#;]{1,32};?)").expect("valid pattern"));
    re.replace_all(s, replace).into_owned()
}

#[cfg(test)]
mod tests {
    use super::unescape;

    #[test]
    fn named_and_numeric_references() {
        assert_eq!(unescape("a &amp; b &lt;c&gt; &quot;d&quot; &#39;e&#x27;"), "a & b <c> \"d\" 'e'");
        assert_eq!(unescape("Zoom 200&#37; &mdash; x&nbsp;y"), "Zoom 200% \u{2014} x\u{a0}y");
    }

    #[test]
    fn legacy_names_work_without_a_semicolon_and_unknown_ones_stay() {
        assert_eq!(unescape("&ampx &copy 1 &bogus; &"), "&x \u{a9} 1 &bogus; &");
        assert_eq!(unescape("&hellip no semicolon &hellip"), "&hellip no semicolon &hellip");
    }

    #[test]
    fn invalid_numeric_references() {
        assert_eq!(unescape("&#0;&#x110000;&#xd800;&#128;&#x1;&#13;"), "\u{fffd}\u{fffd}\u{fffd}\u{20ac}\r");
    }
}
