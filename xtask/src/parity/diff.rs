//! A unified diff of two texts, cut the way Python's `difflib.unified_diff` cuts it: the longest
//! matching block first, then the blocks on either side of it.

use crate::move_check::split_lines;

/// A matching block: `size` lines from `a[a_at..]` equal `b[b_at..]`.
type Block = (usize, usize, usize);

/// One step of turning `a` into `b`: its tag and the line ranges it covers in each.
type Opcode = (char, usize, usize, usize, usize);

fn longest_match(a: &[&str], b: &[&str], (alo, ahi, blo, bhi): (usize, usize, usize, usize)) -> Block {
    let (mut best_i, mut best_j, mut best_size) = (alo, blo, 0);
    let mut previous = vec![0usize; bhi - blo + 1];
    for (i, line) in a.iter().enumerate().take(ahi).skip(alo) {
        let mut current = vec![0usize; bhi - blo + 1];
        for j in blo..bhi {
            if *line == b[j] {
                let size = previous[j - blo] + 1;
                current[j - blo + 1] = size;
                if size > best_size {
                    (best_i, best_j, best_size) = (i + 1 - size, j + 1 - size, size);
                }
            }
        }
        previous = current;
    }
    (best_i, best_j, best_size)
}

fn matching_blocks(a: &[&str], b: &[&str]) -> Vec<Block> {
    let mut queue = vec![(0, a.len(), 0, b.len())];
    let mut found = Vec::new();
    while let Some((alo, ahi, blo, bhi)) = queue.pop() {
        let (i, j, k) = longest_match(a, b, (alo, ahi, blo, bhi));
        if k > 0 {
            found.push((i, j, k));
            if alo < i && blo < j {
                queue.push((alo, i, blo, j));
            }
            if i + k < ahi && j + k < bhi {
                queue.push((i + k, ahi, j + k, bhi));
            }
        }
    }
    found.sort();
    let mut merged: Vec<Block> = Vec::new();
    for (i, j, k) in found {
        match merged.last_mut() {
            Some(last) if last.0 + last.2 == i && last.1 + last.2 == j => last.2 += k,
            _ => merged.push((i, j, k)),
        }
    }
    merged.push((a.len(), b.len(), 0));
    merged
}

fn opcodes(a: &[&str], b: &[&str]) -> Vec<Opcode> {
    let (mut i, mut j) = (0, 0);
    let mut codes = Vec::new();
    for (ai, bj, size) in matching_blocks(a, b) {
        let tag = match (i < ai, j < bj) {
            (true, true) => Some('r'),
            (true, false) => Some('d'),
            (false, true) => Some('i'),
            _ => None,
        };
        if let Some(tag) = tag {
            codes.push((tag, i, ai, j, bj));
        }
        (i, j) = (ai + size, bj + size);
        if size > 0 {
            codes.push(('e', ai, i, bj, j));
        }
    }
    codes
}

/// The opcodes in groups with `context` lines of equal text around each change.
fn grouped(mut codes: Vec<Opcode>, context: usize) -> Vec<Vec<Opcode>> {
    if codes.is_empty() {
        codes.push(('e', 0, 1, 0, 1));
    }
    if let Some(first) = codes.first_mut().filter(|c| c.0 == 'e') {
        *first = ('e', first.1.max(first.2.saturating_sub(context)), first.2, first.3.max(first.4.saturating_sub(context)), first.4);
    }
    if let Some(last) = codes.last_mut().filter(|c| c.0 == 'e') {
        *last = ('e', last.1, last.2.min(last.1 + context), last.3, last.4.min(last.3 + context));
    }
    let (mut groups, mut group) = (Vec::new(), Vec::new());
    for (tag, mut i1, i2, mut j1, j2) in codes {
        if tag == 'e' && i2 - i1 > 2 * context {
            group.push((tag, i1, i2.min(i1 + context), j1, j2.min(j1 + context)));
            groups.push(std::mem::take(&mut group));
            i1 = i1.max(i2 - context);
            j1 = j1.max(j2 - context);
        }
        group.push((tag, i1, i2, j1, j2));
    }
    if !(group.is_empty() || (group.len() == 1 && group[0].0 == 'e')) {
        groups.push(group);
    }
    groups
}

fn range(start: usize, stop: usize) -> String {
    let (beginning, length) = (start + 1, stop - start);
    match length {
        1 => beginning.to_string(),
        0 => format!("{},0", beginning - 1),
        _ => format!("{beginning},{length}"),
    }
}

/// The unified diff from `a` to `b` (lines with their line breaks), three lines of context,
/// headed by `--- from` and `+++ to`; empty when they are equal.
pub(super) fn unified_diff(a: &[&str], b: &[&str], from: &str, to: &str) -> String {
    let mut out = String::new();
    for group in grouped(opcodes(a, b), 3) {
        if out.is_empty() {
            out.push_str(&format!("--- {from}\n+++ {to}\n"));
        }
        let (first, last) = (group[0], group[group.len() - 1]);
        out.push_str(&format!("@@ -{} +{} @@\n", range(first.1, last.2), range(first.3, last.4)));
        for (tag, i1, i2, j1, j2) in group {
            if tag == 'e' {
                a[i1..i2].iter().for_each(|line| out.push_str(&format!(" {line}")));
                continue;
            }
            if tag == 'r' || tag == 'd' {
                a[i1..i2].iter().for_each(|line| out.push_str(&format!("-{line}")));
            }
            if tag == 'r' || tag == 'i' {
                b[j1..j2].iter().for_each(|line| out.push_str(&format!("+{line}")));
            }
        }
    }
    out
}

/// The lines of `text` with line breaks kept, and a note after a last line that lacks one.
pub(super) fn diff_lines(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = split_lines(text, true).into_iter().map(str::to_string).collect();
    if let Some(last) = lines.last_mut().filter(|l| !l.ends_with('\n')) {
        last.push_str("\n\\ No newline at end of file\n");
    }
    lines
}
