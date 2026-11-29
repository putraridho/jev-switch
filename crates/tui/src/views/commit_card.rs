//! `/commit` on the full screen: the message the model proposed, in a card to confirm.
//!
//! ```text
//! ━━ COMMIT ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 3 files
//! written in this repo's message style
//! ┊ importer: retry fetches with backoff
//! ┊
//! ┊ fetch() now retries up to `retries` times.
//! src/importer.rs  tests/importer.rs
//! [⏎] Commit   [e] edit message   [p] commit and open a PR   [esc] cancel
//! ```
//!
//! Enter commits, `p` commits and then prepares a pull request, `e` turns the message into
//! a field edited in place (Enter still commits, Shift-Enter or Ctrl-J starts a new line, Esc
//! stops editing), Esc cancels and nothing is committed.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::input::editor::Editor;
use crate::render::look::{self, Look};
use crate::render::sheet::{self, Sheet};
use crate::render::text::count;
use crate::render::truncate_to_width;
use crate::views::interactive::{ctrl, field_key, is_cancel, Drawn, Interactive, Step};

/// What the person chose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitChoice {
    /// Commit with this message.
    Commit(String),
    /// Commit with this message, then prepare a pull request.
    CommitAndPr(String),
}

/// The dashed rule the message stands behind, as on every card.
const BODY_RULE: &str = "┊ ";

/// The card: the files, the message, and whether it is being edited.
pub struct CommitCard {
    files: Vec<String>,
    editor: Editor,
    editing: bool,
    /// Said under the message when Enter found nothing to commit with.
    problem: Option<&'static str>,
}

impl CommitCard {
    pub fn new(files: Vec<String>, message: &str) -> Self {
        let mut editor = Editor::default();
        editor.set(message.trim());
        Self { files, editor, editing: false, problem: None }
    }

    fn message(&self) -> String {
        self.editor.text().trim().to_string()
    }

    /// Enter or `p`: the choice, unless the message is empty.
    fn choose(&mut self, pr: bool) -> Step<Option<CommitChoice>> {
        let message = self.message();
        if message.is_empty() {
            self.problem = Some("the message is empty: press e to write one");
            return Step::Stay;
        }
        Step::Done(Some(if pr { CommitChoice::CommitAndPr(message) } else { CommitChoice::Commit(message) }))
    }

    fn edit_key(&mut self, k: &KeyEvent) -> Step<Option<CommitChoice>> {
        let newline = (k.code == KeyCode::Enter && k.modifiers.intersects(KeyModifiers::SHIFT | KeyModifiers::ALT)) || (k.code == KeyCode::Char('j') && ctrl(k));
        if newline {
            self.editor.insert_char('\n');
        } else if k.code == KeyCode::Enter {
            return self.choose(false);
        } else if k.code == KeyCode::Esc {
            self.editing = false;
        } else if k.code == KeyCode::Char('c') && ctrl(k) {
            return Step::Done(None);
        } else if k.code == KeyCode::Up {
            self.editor.up();
        } else if k.code == KeyCode::Down {
            self.editor.down();
        } else if field_key(&mut self.editor, k) {
            self.problem = None;
        }
        Step::Stay
    }
}

impl Interactive for CommitCard {
    type Out = Option<CommitChoice>;

    fn key(&mut self, k: &KeyEvent) -> Step<Self::Out> {
        if self.editing {
            return self.edit_key(k);
        }
        match k.code {
            _ if is_cancel(k) => Step::Done(None),
            KeyCode::Enter => self.choose(false),
            KeyCode::Char('p') => self.choose(true),
            KeyCode::Char('e') => {
                self.editing = true;
                self.editor.end();
                self.problem = None;
                Step::Stay
            }
            _ => Step::Stay,
        }
    }

    fn paste(&mut self, text: &str) {
        if self.editing {
            self.editor.insert_str(text);
        }
    }

    fn draw(&self, width: usize, _height: usize, lk: &Look) -> Drawn {
        let width = sheet::sheet_width(width);
        let inner = width.saturating_sub(BODY_RULE.len()).max(1);
        let card = Sheet { title: "commit", right: count(self.files.len(), "file"), about: Some("written in this repo's message style".into()), ..Sheet::default() };
        let mut rows = sheet::sheet(&card, width, lk);
        let rule = lk.rule_ink(BODY_RULE);
        let mut cursor = None;
        if self.editing {
            let (lines, (r, c)) = self.editor.layout(inner);
            cursor = Some((rows.len() + r, BODY_RULE.chars().count() + c));
            rows.extend(lines.iter().map(|l| truncate_to_width(&format!("{rule}{}", lk.ink(l)), width)));
        } else {
            for line in self.editor.text().lines() {
                let wrapped = if line.is_empty() { vec![String::new()] } else { crate::render::wrap_to_width(line, inner) };
                rows.extend(wrapped.iter().map(|l| truncate_to_width(&format!("{rule}{}", lk.ink(l)), width)));
            }
        }
        if let Some(p) = self.problem {
            rows.push(truncate_to_width(&lk.alert(p), width));
        }
        let files = Sheet { title: "", files: self.files.clone(), ..Sheet::default() };
        rows.extend(sheet::sheet(&files, width, lk).into_iter().skip(1));
        rows.push(String::new());
        let keys: &[(&str, &str)] = if self.editing {
            &[("⏎", "Commit"), ("⇧⏎", "new line"), ("esc", "done editing")]
        } else {
            &[("⏎", "Commit"), ("e", "edit message"), ("p", "commit and open a PR"), ("esc", "cancel")]
        };
        rows.push(look::keys(keys, width, lk));
        Drawn { rows, cursor }
    }
}

/// The message out of the model's answer: the text of a fenced block when there is one
/// (the prompt asks for a ```commit block), else the whole answer.
pub fn message_from_answer(answer: &str) -> String {
    let mut inside = None::<Vec<&str>>;
    for line in answer.lines() {
        let fence = line.trim_start().starts_with("```");
        match inside.as_mut() {
            None if fence => inside = Some(Vec::new()),
            Some(lines) if fence => return lines.join("\n").trim().to_string(),
            Some(lines) => lines.push(line),
            None => {}
        }
    }
    answer.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::Style;
    use crate::views::interactive::{plain, press_all};

    fn lk() -> Look {
        Look::with(Style::off(), crate::render::ColorDepth::TrueColor, crate::render::look::DARK)
    }

    fn card() -> CommitCard {
        CommitCard::new(vec!["src/importer.rs".into(), "tests/importer.rs".into()], "importer: retry fetches\n\nfetch() now retries.\n")
    }

    #[test]
    fn the_card_shows_the_proposed_message_files_and_keys() {
        assert_eq!(
            card().draw(60, 30, &lk()).rows,
            [
                "━━ COMMIT ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 2 files",
                "written in this repo's message style",
                "┊ importer: retry fetches",
                "┊ ",
                "┊ fetch() now retries.",
                "src/importer.rs  tests/importer.rs",
                "",
                "[⏎] Commit   [e] edit message   [p] commit and open a PR",
            ]
        );
    }

    #[test]
    fn enter_commits_p_adds_a_pr_and_esc_cancels() {
        assert_eq!(press_all(&mut card(), &[plain(KeyCode::Enter)]), Some(Some(CommitChoice::Commit("importer: retry fetches\n\nfetch() now retries.".into()))));
        assert!(matches!(press_all(&mut card(), &[plain(KeyCode::Char('p'))]), Some(Some(CommitChoice::CommitAndPr(_)))));
        assert_eq!(press_all(&mut card(), &[plain(KeyCode::Char('x')), plain(KeyCode::Esc)]), Some(None));
    }

    #[test]
    fn e_edits_the_message_in_place() {
        let mut c = card();
        c.key(&plain(KeyCode::Char('e')));
        let drawn = c.draw(60, 30, &lk());
        assert!(drawn.rows.last().unwrap().starts_with("[⏎] Commit   [⇧⏎] new line   [esc] done editing"), "{:?}", drawn.rows);
        assert_eq!(drawn.cursor, Some((4, 22)), "at the end of the message");
        for ch in " Twice.".chars() {
            c.key(&plain(KeyCode::Char(ch)));
        }
        c.key(&KeyEvent::new(KeyCode::Char('j'), KeyModifiers::CONTROL));
        c.key(&plain(KeyCode::Char('x')));
        c.key(&plain(KeyCode::Esc));
        assert!(!c.editing, "Esc stops editing, it does not cancel");
        assert_eq!(c.key(&plain(KeyCode::Enter)), Step::Done(Some(CommitChoice::Commit("importer: retry fetches\n\nfetch() now retries. Twice.\nx".into()))));
    }

    #[test]
    fn an_empty_message_is_not_committed() {
        let mut c = CommitCard::new(vec!["a".into()], "  ");
        assert_eq!(c.key(&plain(KeyCode::Enter)), Step::Stay);
        assert!(c.draw(60, 30, &lk()).rows.iter().any(|r| r.contains("the message is empty")));
    }

    #[test]
    fn the_message_comes_out_of_a_fenced_block_or_the_whole_answer() {
        assert_eq!(message_from_answer("Here it is:\n```commit\nfix: a\n\nwhy\n```\nDone."), "fix: a\n\nwhy");
        assert_eq!(message_from_answer("  fix: b \n"), "fix: b");
    }
}
