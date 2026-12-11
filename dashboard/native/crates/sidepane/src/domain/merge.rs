//! Lines that changed between two versions of a file, and the merge by line when Claude wrote a
//! file you had unsaved edits in. Small on purpose: one changed stretch per side, found by the
//! lines both versions share at the start and at the end. That is what one turn's edit and one
//! person's typing look like; where the two stretches overlap, Keep both keeps each side's whole
//! stretch, Claude's first.

use std::collections::BTreeSet;
use std::ops::Range;

/// The stretch that changed from `old` to `new`: `old[old_lines]` became `new[new_lines]`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Stretch {
    /// The lines of the old version it replaced.
    pub old_lines: Range<usize>,
    /// The lines of the new version that replaced them.
    pub new_lines: Range<usize>,
}

/// What changed from `old` to `new`, or `None` when they are the same.
pub fn stretch<S: AsRef<str>>(old: &[S], new: &[S]) -> Option<Stretch> {
    let same = |a: &S, b: &S| a.as_ref() == b.as_ref();
    let head = old.iter().zip(new).take_while(|(a, b)| same(a, b)).count();
    if head == old.len() && head == new.len() {
        return None;
    }
    let room = old.len().min(new.len()) - head;
    let tail = old.iter().rev().zip(new.iter().rev()).take(room).take_while(|(a, b)| same(a, b)).count();
    Some(Stretch { old_lines: head..old.len() - tail, new_lines: head..new.len() - tail })
}

/// The lines of `new` (from 0) that are not in `old` where they were.
pub fn changed_lines<S: AsRef<str>>(old: &[S], new: &[S]) -> BTreeSet<usize> {
    stretch(old, new).map(|s| s.new_lines.collect()).unwrap_or_default()
}

/// A merge by line.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Merged {
    /// The merged lines.
    pub lines: Vec<String>,
    /// Which of them (from 0) are yours, still unsaved.
    pub yours: BTreeSet<usize>,
    /// Which are Claude's.
    pub claudes: BTreeSet<usize>,
    /// Whether the two stretches touched, so both were kept whole.
    pub overlapped: bool,
}

/// Keep both: `base` is the file as you opened it, `mine` your unsaved lines, `theirs` what
/// Claude wrote.
pub fn keep_both(base: &[String], mine: &[String], theirs: &[String]) -> Merged {
    let (Some(m), Some(t)) = (stretch(base, mine), stretch(base, theirs)) else {
        // One side changed nothing: the other is the merge.
        let (lines, yours) = if stretch(base, mine).is_some() { (mine.to_vec(), changed_lines(base, mine)) } else { (theirs.to_vec(), BTreeSet::new()) };
        let claudes = if yours.is_empty() { changed_lines(base, theirs) } else { BTreeSet::new() };
        return Merged { lines, yours, claudes, overlapped: false };
    };
    if mine == theirs {
        return Merged { lines: mine.to_vec(), yours: BTreeSet::new(), claudes: m.new_lines.collect(), overlapped: false };
    }
    let apart = before(&m.old_lines, &t.old_lines) || before(&t.old_lines, &m.old_lines);
    let mut out = Merged::default();
    if apart {
        // Each side's stretch replaces its own lines of the base.
        let (first, second) = if m.old_lines.start <= t.old_lines.start { ((&m, mine, true), (&t, theirs, false)) } else { ((&t, theirs, false), (&m, mine, true)) };
        let mut at = 0;
        for (s, side, is_mine) in [first, second] {
            out.lines.extend_from_slice(&base[at..s.old_lines.start]);
            push_side(&mut out, &side[s.new_lines.clone()], is_mine);
            at = s.old_lines.end;
        }
        out.lines.extend_from_slice(&base[at..]);
        return out;
    }
    // They overlap: the union of both stretches, Claude's version of it, then yours.
    let start = m.old_lines.start.min(t.old_lines.start);
    let end = m.old_lines.end.max(t.old_lines.end);
    let span = |side: &[String]| -> Vec<String> {
        let grown = side.len() as isize - base.len() as isize;
        side[start..(end as isize + grown) as usize].to_vec()
    };
    out.lines.extend_from_slice(&base[..start]);
    push_side(&mut out, &span(theirs), false);
    push_side(&mut out, &span(mine), true);
    out.lines.extend_from_slice(&base[end..]);
    out.overlapped = true;
    out
}

/// Whether stretch `a` ends before `b` starts. Touching counts as apart only when both replace
/// lines: an insertion at the other's edge could go on either side of it.
fn before(a: &Range<usize>, b: &Range<usize>) -> bool {
    a.end < b.start || (a.end == b.start && !a.is_empty() && !b.is_empty())
}

fn push_side(out: &mut Merged, lines: &[String], mine: bool) {
    for line in lines {
        let at = out.lines.len();
        out.lines.push(line.clone());
        if mine {
            out.yours.insert(at);
        } else {
            out.claudes.insert(at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(str::to_owned).collect()
    }

    #[test]
    fn the_changed_stretch_is_found_from_both_ends() {
        let old = lines("a\nb\nc\nd");
        assert_eq!(stretch(&old, &old), None);
        assert_eq!(stretch(&old, &lines("a\nB\nc\nd")), Some(Stretch { old_lines: 1..2, new_lines: 1..2 }));
        assert_eq!(stretch(&old, &lines("a\nb\nx\ny\nc\nd")), Some(Stretch { old_lines: 2..2, new_lines: 2..4 }));
        assert_eq!(stretch(&old, &lines("a\nd")), Some(Stretch { old_lines: 1..3, new_lines: 1..1 }));
        assert_eq!(changed_lines(&lines("a\na"), &lines("a\na\na")), BTreeSet::from([2]));
    }

    #[test]
    fn edits_apart_are_both_applied() {
        let base = lines("1\n2\n3\n4\n5\n6");
        let mine = lines("1\n2\n3\n4\n5\nsix");
        let theirs = lines("one\n2\n3\n4\n5\n6");
        let merged = keep_both(&base, &mine, &theirs);
        assert_eq!(merged.lines, lines("one\n2\n3\n4\n5\nsix"));
        assert_eq!(merged.yours, BTreeSet::from([5]));
        assert_eq!(merged.claudes, BTreeSet::from([0]));
        assert!(!merged.overlapped);
    }

    #[test]
    fn overlapping_edits_keep_both_claudes_first() {
        let base = lines("a\nb\nc");
        let mine = lines("a\nmine\nc");
        let theirs = lines("a\ntheirs\nc");
        let merged = keep_both(&base, &mine, &theirs);
        assert_eq!(merged.lines, lines("a\ntheirs\nmine\nc"));
        assert_eq!(merged.claudes, BTreeSet::from([1]));
        assert_eq!(merged.yours, BTreeSet::from([2]));
        assert!(merged.overlapped);
    }

    #[test]
    fn one_side_unchanged_gives_the_other() {
        let base = lines("a\nb");
        assert_eq!(keep_both(&base, &base, &lines("a\nB")).lines, lines("a\nB"));
        assert_eq!(keep_both(&base, &lines("A\nb"), &base).yours, BTreeSet::from([0]));
        let same = keep_both(&base, &lines("a\nz"), &lines("a\nz"));
        assert!(same.yours.is_empty());
    }
}
