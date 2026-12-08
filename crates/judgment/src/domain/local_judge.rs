//! The judgment used when Jev is not asked (no key) or gives no answer: keyword rules over the
//! request, tuned against Jev's own labels on a held-out set. It is deliberately conservative:
//! when unsure it says Unclear, which keeps the everyday model, and it only claims light work
//! (a lookup or explanation) when nothing in the request asks for a change, a fix or security.
//! Performs no IO.

use jev_catalog::domain::model_table::TaskType;

/// What the local rules make of one request, in the shape routing reads from Jev.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LocalJudgment {
    pub task: TaskType,
    /// How sure the rules are; only light work reaches the confident-switch level.
    pub task_confidence: f64,
    /// Whether the request asks for a change.
    pub edit_p: f64,
    /// Whether it continues the previous work: a short request with no task cue does.
    pub continues_p: f64,
}

/// Up to this many words with no task cue reads as a follow-up ("yes, do it").
const FOLLOW_UP_WORDS: usize = 8;
/// A simple edit is short; a longer request with the same words is a feature.
const SIMPLE_EDIT_MAX_WORDS: usize = 30;
/// A failure description at least this long is debugging, not a quick fix.
const HARD_DEBUG_MIN_WORDS: usize = 20;

/// Confidence for light work and for a request that opens with an action ("add ...", "fix
/// ..."): at the confident-switch level, so a lookup can move to the cheap model mid-session and
/// the next clear request can move back.
const CLEAR_CONFIDENCE: f64 = 0.75;
/// Confidence for everything else the rules recognise: a new task, but not confident enough
/// to leave a warm provider that can do the work.
const CUE_CONFIDENCE: f64 = 0.6;
/// No cue at all.
const NO_CUE_CONFIDENCE: f64 = 0.3;
/// How sure the rules are that a change is asked for: an opening verb is clear; a verb further
/// in stays below the edit threshold, so it never turns a weak security word into security work.
const OPENS_WITH_EDIT_P: f64 = 0.9;
const MENTIONS_EDIT_P: f64 = 0.4;
const NO_EDIT_P: f64 = 0.1;
/// A recognised new request continues the previous work with this probability.
const NEW_TASK_CONTINUES: f64 = 0.3;

/// Open questions. Yes/no questions ("is this safe?", "can we...") and "why" are left out: in
/// Jev's labels they are mostly reviews, judgment calls or debugging.
const QUESTION_STARTS: &[&str] = &[
    "what", "what's", "where", "where's", "how", "which", "who", "when", "explain", "describe", "show",
    "find", "locate", "trace", "list", "summarize", "summarise", "apa", "bagaimana", "dimana",
    "jelaskan", "tunjukkan", "cari",
];
const EXPLAIN_WORDS: &[&str] = &["explain", "describe", "jelaskan", "overview", "summarize", "summarise", "understand"];
const EXPLAIN_PHRASES: &[&str] =
    &["walk me through", "where is", "where are", "where do", "how does", "how do", "what does", "what is", "which file"];
/// Verbs that ask for a change wherever they appear.
const EDIT_WORDS: &[&str] = &[
    "add", "implement", "create", "write", "refactor", "fix", "migrate", "introduce", "extract",
    "remove", "delete", "replace", "convert", "tambah", "tambahkan", "tambahin", "menambahkan", "buat",
    "buatkan", "buatin", "bikin", "membuat", "ubah", "ubahin", "mengubah", "ganti", "perbaiki",
    "memperbaiki", "benerin", "hapus", "hapusin", "menghapus",
];
/// Verbs that are also nouns ("the build", "the last update"): a change only when they open the
/// request or follow a joining word ("... and then update it").
const NOUN_VERBS: &[&str] = &["build", "change", "update", "make", "support", "move"];
const VERB_JOINERS: &[&str] = &["and", "then", "also", "to", "please", "pls"];
/// Polite openings skipped before reading the first word ("please add", "can you fix").
const LEAD_INS: &[&[&str]] = &[&["please"], &["pls"], &["can", "you"], &["could", "you"], &["would", "you"], &["let's"], &["lets"], &["tolong"], &["coba"]];
/// Words that describe a failure. "error" and "timeout" are left out: "add error handling" and
/// "add a timeout" are features.
const DEBUG_WORDS: &[&str] = &[
    "bug", "bugs", "crash", "crashes", "crashing", "exception", "fails", "failing", "failed", "failure",
    "broken", "regression", "flaky", "panic", "panics", "hang", "hangs", "hanging", "deadlock", "race",
    "intermittent", "intermittently", "wrong", "stuck",
];
const DEBUG_PHRASES: &[&str] = &["not working", "doesn't work", "does not work", "stopped working", "tidak jalan", "gak jalan"];
const REVIEW_WORDS: &[&str] = &["review", "critique", "nitpick"];
const REVIEW_PHRASES: &[&str] = &["look over", "sanity check", "code smell"];
const SIMPLE_EDIT_WORDS: &[&str] = &["rename", "typo", "typos", "bump", "spelling", "comment", "tweak", "reword"];
const SIMPLE_EDIT_PHRASES: &[&str] = &["remove unused", "remove the unused", "one line", "one-line"];
const FRONTEND_WORDS: &[&str] = &[
    "css", "tailwind", "svelte", "react", "component", "components", "ui", "button", "modal", "layout",
    "style", "styles", "frontend", "tsx", "jsx", "page", "html",
];
/// Security words that make a request more than a lookup even when it reads like one.
const SENSITIVE_WORDS: &[&str] = &[
    "auth", "token", "tokens", "secret", "secrets", "password", "passwords", "credential",
    "credentials", "permission", "permissions", "session", "sessions", "cookie", "cookies", "jwt",
    "oauth", "csrf", "xss", "injection", "vulnerability", "vulnerabilities", "security", "encrypt",
    "encryption",
];

/// Judge `request` with the local rules.
pub fn judge(request: &str) -> LocalJudgment {
    let text = Text::new(request);
    let opens_with_edit = text.starts_with_any(EDIT_WORDS) || text.starts_with_any(NOUN_VERBS);
    let edits = opens_with_edit || text.any_word(EDIT_WORDS) || text.joined_verb(NOUN_VERBS);
    let debug = text.any_word(DEBUG_WORDS) || text.any_phrase(DEBUG_PHRASES);
    let review = text.any_word(REVIEW_WORDS) || text.any_phrase(REVIEW_PHRASES);
    let simple = text.any_word(SIMPLE_EDIT_WORDS) || text.any_phrase(SIMPLE_EDIT_PHRASES);
    let asks = !opens_with_edit && (text.starts_with_any(QUESTION_STARTS) || text.any_word(EXPLAIN_WORDS) || text.any_phrase(EXPLAIN_PHRASES));
    let sensitive = text.any_word(SENSITIVE_WORDS);
    let words = text.words.len();
    let edit_p = if opens_with_edit || (simple && words <= SIMPLE_EDIT_MAX_WORDS) {
        OPENS_WITH_EDIT_P
    } else if edits {
        MENTIONS_EDIT_P
    } else {
        NO_EDIT_P
    };
    let pick = |task: TaskType, task_confidence: f64| LocalJudgment { task, task_confidence, edit_p, continues_p: NEW_TASK_CONTINUES };
    if review {
        return pick(TaskType::Review, CUE_CONFIDENCE);
    }
    if debug && words >= HARD_DEBUG_MIN_WORDS && !opens_with_edit {
        return pick(TaskType::HardDebug, CUE_CONFIDENCE);
    }
    if asks && !edits && !simple && !debug && !sensitive {
        return pick(TaskType::Explain, CLEAR_CONFIDENCE);
    }
    if simple && words <= SIMPLE_EDIT_MAX_WORDS && !debug && !sensitive {
        return pick(TaskType::SimpleEdit, CUE_CONFIDENCE);
    }
    if edits || debug {
        let task = if text.any_word(FRONTEND_WORDS) { TaskType::Frontend } else { TaskType::Feature };
        let confidence = if opens_with_edit { CLEAR_CONFIDENCE } else { CUE_CONFIDENCE };
        return pick(task, confidence);
    }
    if words <= FOLLOW_UP_WORDS {
        return LocalJudgment { task: TaskType::Unclear, task_confidence: 0.0, edit_p, continues_p: 1.0 };
    }
    pick(TaskType::Unclear, NO_CUE_CONFIDENCE)
}

/// The request lowercased, as words and as one space-joined string for phrases.
struct Text {
    words: Vec<String>,
    joined: String,
}

impl Text {
    fn new(request: &str) -> Self {
        let lower = request.to_lowercase().replace(['\u{2019}', '\u{2018}'], "'");
        let mut words: Vec<String> = lower
            .split(|c: char| !(c.is_alphanumeric() || c == '\''))
            .filter(|w| !w.is_empty())
            .map(str::to_string)
            .collect();
        let joined = format!(" {} ", words.join(" "));
        while let Some(lead) = LEAD_INS.iter().find(|lead| words.len() > lead.len() && words.iter().zip(lead.iter()).all(|(w, l)| w == l)) {
            words.drain(..lead.len());
        }
        Self { words, joined }
    }

    fn any_word(&self, list: &[&str]) -> bool {
        self.words.iter().any(|w| list.contains(&w.as_str()))
    }

    fn any_phrase(&self, list: &[&str]) -> bool {
        list.iter().any(|p| self.joined.contains(&format!(" {p} ")))
    }

    /// Whether a word of `list` opens the request or follows a joining word.
    fn joined_verb(&self, list: &[&str]) -> bool {
        self.words.iter().enumerate().any(|(i, w)| list.contains(&w.as_str()) && (i == 0 || VERB_JOINERS.contains(&self.words[i - 1].as_str())))
    }

    fn starts_with_any(&self, list: &[&str]) -> bool {
        self.words.first().is_some_and(|w| list.contains(&w.as_str()))
    }
}

#[cfg(test)]
mod tests;
