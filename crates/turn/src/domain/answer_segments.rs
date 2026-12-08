//! An answer written in several pieces, with tool calls between them.
//!
//! Some providers (Claude Code among them) report the turn's answer as every piece of text
//! the model wrote, run together with nothing in between: "…let me check the format:It
//! builds with no warnings." The pieces arrive on their own as they are written, so the
//! answer can be put back together with each piece as its own paragraph.

/// The separator between two pieces of an answer: a paragraph break.
pub const PIECE_BREAK: &str = "\n\n";

/// When `answer` is the pieces `segments[i..]` (for some `i`) run together, in order and
/// nothing else, that answer with each piece as its own paragraph. `None` when it is not,
/// so the caller keeps the answer as the provider gave it.
pub fn rejoin(answer: &str, segments: &[&str]) -> Option<String> {
    (0..segments.len()).find_map(|start| {
        let tail = &segments[start..];
        made_of(answer, tail).then(|| tail.iter().map(|s| s.trim()).collect::<Vec<_>>().join(PIECE_BREAK))
    })
}

fn made_of(answer: &str, pieces: &[&str]) -> bool {
    let mut remaining = answer;
    for piece in pieces {
        let Some(rest) = remaining.trim_start().strip_prefix(piece.trim()) else { return false };
        remaining = rest;
    }
    !pieces.is_empty() && remaining.trim().is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_together_pieces_become_paragraphs() {
        let pieces = ["Let me check the format:", "It builds with no warnings."];
        assert_eq!(
            rejoin("Let me check the format:It builds with no warnings.", &pieces).as_deref(),
            Some("Let me check the format:\n\nIt builds with no warnings."),
        );
    }

    #[test]
    fn an_answer_of_only_the_later_pieces_keeps_those() {
        let pieces = ["Checking.", "Found it.", "All tests pass."];
        assert_eq!(rejoin("Found it.All tests pass.", &pieces).as_deref(), Some("Found it.\n\nAll tests pass."));
        assert_eq!(rejoin("All tests pass.", &pieces).as_deref(), Some("All tests pass."));
    }

    #[test]
    fn an_answer_already_spaced_out_is_spaced_the_same_way() {
        let pieces = ["One.", "Two."];
        assert_eq!(rejoin("One.\n\nTwo.\n", &pieces).as_deref(), Some("One.\n\nTwo."));
    }

    #[test]
    fn an_answer_with_other_text_is_left_alone() {
        assert_eq!(rejoin("Something else entirely.", &["One.", "Two."]), None);
        assert_eq!(rejoin("One.Two.Three.", &["One.", "Two."]), None);
        assert_eq!(rejoin("anything", &[]), None);
    }
}
