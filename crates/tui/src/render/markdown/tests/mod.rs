//! Tests for `answer_text`, by what they exercise.

use super::*;
use crate::render::ansi::strip_ansi;
use crate::render::test_facts::*;
use crate::render::width::display_width;
use crate::render::look::Look;
use crate::render::MIN_WIDTH;

/// The painter the answer uses on this terminal.
fn lk() -> Look {
    Look::new(ON)
}

/// Inline code as drawn: ink on the raised colour.
fn code(s: &str) -> String {
    lk().on_raised(&lk().ink(s))
}

mod code;
mod inline;
mod layout;
mod safety;
mod tables;
