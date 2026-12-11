//! Lexing a Rust source just far enough to measure it: comments, strings and char literals are
//! blanked, then braces are matched to find the `#[cfg(test)]` items and the function bodies.

use std::collections::BTreeSet;

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn blank(text: &[char]) -> Vec<char> {
    text.iter().map(|&c| if c == '\n' { '\n' } else { ' ' }).collect()
}

fn find(code: &[char], needle: &[char], from: usize) -> Option<usize> {
    if from > code.len() {
        return None;
    }
    code[from..].windows(needle.len()).position(|w| w == needle).map(|p| p + from)
}

/// The end of the opening of a raw string (`r"`, `br##"`) at `i`, with its number of `#`.
fn raw_string_open(src: &[char], i: usize) -> Option<(usize, usize)> {
    let mut k = i;
    if src.get(k) == Some(&'b') {
        k += 1;
    }
    if src.get(k) != Some(&'r') {
        return None;
    }
    k += 1;
    let hashes = src[k..].iter().take_while(|&&c| c == '#').count();
    (src.get(k + hashes) == Some(&'"')).then_some((k + hashes + 1, hashes))
}

/// The end of the char literal at `i` (which holds `'`), or `None` for a lifetime or a label.
fn char_literal_end(src: &[char], i: usize) -> Option<usize> {
    let at = |k: usize| src.get(k).copied();
    let closes = |k: usize| (at(k) == Some('\'')).then_some(k + 1);
    let first = at(i + 1)?;
    if first != '\\' {
        return (first != '\'' && first != '\n').then(|| closes(i + 2)).flatten();
    }
    let hex = |k: usize| at(k).is_some_and(|c| c.is_ascii_hexdigit());
    if at(i + 2) == Some('x') && hex(i + 3) && hex(i + 4) {
        if let Some(end) = closes(i + 5) {
            return Some(end);
        }
    }
    if at(i + 2) == Some('u') && at(i + 3) == Some('{') {
        let digits = src[i + 4..].iter().take_while(|&&c| c.is_ascii_hexdigit() || c == '_').count();
        if digits > 0 && at(i + 4 + digits) == Some('}') {
            if let Some(end) = closes(i + 5 + digits) {
                return Some(end);
            }
        }
    }
    at(i + 2).filter(|&c| c != '\n').and_then(|_| closes(i + 3))
}

/// `src` with comments, string and char literals replaced by spaces (newlines kept).
pub(super) fn blank_out(src: &[char]) -> Vec<char> {
    let mut out: Vec<char> = Vec::with_capacity(src.len());
    let n = src.len();
    let mut i = 0;
    while i < n {
        let c = src[i];
        let word_start = i == 0 || !is_word(src[i - 1]);
        let raw = if (c == 'r' || c == 'b') && word_start { raw_string_open(src, i) } else { None };
        let next = src.get(i + 1).copied();
        if c == '/' && next == Some('/') {
            let j = src[i..].iter().position(|&x| x == '\n').map_or(n, |p| p + i);
            out.extend(std::iter::repeat_n(' ', j - i));
            i = j;
        } else if c == '/' && next == Some('*') {
            let (mut depth, mut j) = (1, i + 2);
            while j < n && depth > 0 {
                match (src[j], src.get(j + 1)) {
                    ('/', Some('*')) => (depth, j) = (depth + 1, j + 2),
                    ('*', Some('/')) => (depth, j) = (depth - 1, j + 2),
                    _ => j += 1,
                }
            }
            out.extend(blank(&src[i..j]));
            i = j;
        } else if let Some((open_end, hashes)) = raw {
            let mut end = vec!['"'];
            end.extend(std::iter::repeat_n('#', hashes));
            let j = find(src, &end, open_end).map_or(n, |p| p + end.len());
            out.extend(blank(&src[i..j]));
            i = j;
        } else if c == '"' || (c == 'b' && word_start && next == Some('"')) {
            let mut j = i + if c == 'b' { 2 } else { 1 };
            while j < n && src[j] != '"' {
                j += if src[j] == '\\' { 2 } else { 1 };
            }
            let j = (j + 1).min(n);
            out.extend(blank(&src[i..j]));
            i = j;
        } else if let Some(end) = (c == '\'').then(|| char_literal_end(src, i)).flatten() {
            out.extend(std::iter::repeat_n(' ', end - i));
            i = end;
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// The index of the `}` matching the `{` at `open_at` (the last index if unbalanced).
fn match_brace(code: &[char], open_at: usize) -> usize {
    let mut depth = 0i64;
    for (j, &c) in code.iter().enumerate().skip(open_at) {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return j;
                }
            }
            _ => {}
        }
    }
    code.len().saturating_sub(1)
}

/// The index of the `{` that opens the item starting at `start`, or `None` if a `;` comes first.
fn body_start(code: &[char], start: usize) -> Option<usize> {
    let mut paren = 0i64;
    for (j, &c) in code.iter().enumerate().skip(start) {
        match c {
            '(' | '[' => paren += 1,
            ')' | ']' => paren -= 1,
            ';' if paren <= 0 => return None,
            '{' if paren <= 0 => return Some(j),
            _ => {}
        }
    }
    None
}

/// The end of the item starting at `start`: its `;` or its matching `}`.
fn item_end(code: &[char], start: usize) -> usize {
    match body_start(code, start) {
        Some(body) => match_brace(code, body),
        None => find(code, &[';'], start).unwrap_or(code.len().saturating_sub(1)),
    }
}

fn skip_ws(code: &[char], mut j: usize) -> usize {
    while code.get(j).is_some_and(|c| c.is_whitespace()) {
        j += 1;
    }
    j
}

/// Match `parts` in order at `at`, with whitespace allowed between them; the index after the last.
fn match_tokens(code: &[char], at: usize, parts: &[&str]) -> Option<usize> {
    let mut j = at;
    for part in parts {
        j = skip_ws(code, j);
        for ch in part.chars() {
            if code.get(j) != Some(&ch) {
                return None;
            }
            j += 1;
        }
    }
    Some(j)
}

/// The index after any `#[...]` attributes that start at or after `j`.
fn skip_attributes(code: &[char], mut j: usize) -> usize {
    while let Some(open) = match_tokens(code, j, &["#", "["]) {
        let (mut depth, mut p) = (0i64, open - 1);
        while p < code.len() {
            depth += i64::from(code[p] == '[');
            depth -= i64::from(code[p] == ']');
            p += 1;
            if depth == 0 {
                break;
            }
        }
        j = p;
    }
    j
}

const CFG_TEST: [&str; 7] = ["#", "[", "cfg", "(", "test", ")", "]"];

/// A function's name, the line it starts on, and its length in lines.
pub(super) type Function = (String, usize, usize);

fn function_name(code: &[char], at: usize) -> Option<(String, usize)> {
    if code.get(at) != Some(&'f') || code.get(at + 1) != Some(&'n') || (at > 0 && is_word(code[at - 1])) {
        return None;
    }
    let after = skip_ws(code, at + 2);
    if after == at + 2 || !code.get(after).is_some_and(|&c| c.is_ascii_alphabetic() || c == '_') {
        return None;
    }
    let len = code[after..].iter().take_while(|&&c| c.is_ascii_alphanumeric() || c == '_').count();
    Some((code[after..after + len].iter().collect(), after + len))
}

/// Production line count and the functions of one file's text.
pub(super) fn analyse(text: &str) -> (usize, Vec<Function>) {
    let src: Vec<char> = text.chars().collect();
    let code = blank_out(&src);
    let newlines: Vec<usize> = code.iter().enumerate().filter(|(_, &c)| c == '\n').map(|(i, _)| i).collect();
    let line_of = |index: usize| 1 + newlines.partition_point(|&p| p < index);
    let total = text.matches('\n').count() + usize::from(!(text.is_empty() || text.ends_with('\n')));
    let (mut spans, mut test_lines) = (Vec::new(), BTreeSet::new());
    let mut at = 0;
    while at < code.len() {
        match match_tokens(&code, at, &CFG_TEST).filter(|_| code[at] == '#') {
            Some(matched) => {
                let end = item_end(&code, skip_attributes(&code, matched));
                spans.push((at, end));
                test_lines.extend(line_of(at)..=line_of(end));
                at = matched;
            }
            None => at += 1,
        }
    }
    let mut fns = Vec::new();
    let mut at = 0;
    while at < code.len() {
        let Some((name, end)) = function_name(&code, at) else {
            at += 1;
            continue;
        };
        if !spans.iter().any(|&(a, b)| a <= at && at <= b) {
            if let Some(body) = body_start(&code, end) {
                let (first, last) = (line_of(at), line_of(match_brace(&code, body)));
                fns.push((name, first, last - first + 1));
            }
        }
        at = end;
    }
    (total - test_lines.len(), fns)
}
