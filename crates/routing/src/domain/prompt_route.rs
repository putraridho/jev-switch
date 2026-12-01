//! A model or provider the person names in a message: "use claude", "review this with opus",
//! "don't use codex". It holds for that one turn; the `/model` pin is not touched.
//!
//! Prompts often only *mention* a provider ("fix the integration with claude"), so a name
//! counts only inside an instruction: a routing phrase that starts a clause, or one that
//! ends a sentence. Quoted text, code, pastes and `>` lines are never read.

use jev_catalog::domain::model_table::{find, models, ModelSpec};
use jev_shared::ProviderId;

use crate::domain::decide::Pin;

/// What one message asks of routing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PromptRoute {
    /// The provider or model asked for.
    pub want: Option<Pin>,
    /// Providers or models ruled out; never [`Pin::Auto`].
    pub avoid: Vec<Pin>,
    /// Different targets asked for at once; none of them is taken.
    pub unclear: Vec<Pin>,
}

impl PromptRoute {
    /// Reading messages is on unless `JEV_PROMPT_ROUTE` turns it off.
    pub fn enabled(setting: Option<&str>) -> bool {
        !setting.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "off" | "0" | "false" | "no"))
    }

    pub fn read(message: &str) -> Self {
        let mut asked: Vec<(Pin, bool)> = Vec::new();
        for sentence in sentences(&prose(message)) {
            for (pin, wanted) in directives(&sentence) {
                asked.retain(|(p, _)| *p != pin);
                asked.push((pin, wanted));
            }
        }
        let mut route = Self::default();
        let mut wanted = Vec::new();
        for (pin, want) in asked {
            if want { wanted.push(pin) } else { route.avoid.push(pin) }
        }
        let narrowed: Vec<Pin> = wanted
            .iter()
            .filter(|p| !matches!(p, Pin::Provider(only) if wanted.iter().any(|o| matches!(o, Pin::Model(q, _) if q == only))))
            .cloned()
            .collect();
        match narrowed.as_slice() {
            [] => {}
            [one] => route.want = Some(one.clone()),
            _ => route.unclear = narrowed,
        }
        route
    }

    pub fn is_empty(&self) -> bool {
        self.want.is_none() && self.avoid.is_empty() && self.unclear.is_empty()
    }

    /// Whether the message ruled this model out.
    pub fn rules_out(&self, provider: ProviderId, id: &str) -> bool {
        self.avoid.iter().any(|a| match a {
            Pin::Auto => false,
            Pin::Provider(p) => *p == provider,
            Pin::Model(p, model) => *p == provider && model == id,
        })
    }

    /// The pin this turn runs under instead of `standing`, when the message changes it: the
    /// target asked for, or automatic routing when the standing pin was ruled out. Asking
    /// for the provider of a pinned model keeps that model.
    pub fn replaces(&self, standing: &Pin) -> Option<Pin> {
        if let Some(want) = &self.want {
            let kept = matches!((want, standing), (Pin::Provider(p), Pin::Model(q, id)) if p == q && !self.rules_out(*q, id));
            return (!kept).then(|| want.clone());
        }
        let ruled_out = match standing {
            Pin::Auto => false,
            Pin::Provider(p) => self.avoid.contains(&Pin::Provider(*p)),
            Pin::Model(p, id) => self.rules_out(*p, id),
        };
        ruled_out.then_some(Pin::Auto)
    }

    /// For the `[route]` line, e.g. `your message asks for codex`.
    pub fn describe(&self) -> Option<String> {
        let list = |pins: &[Pin]| pins.iter().map(Pin::to_string).collect::<Vec<_>>().join(", ");
        let mut parts = Vec::new();
        if let Some(want) = &self.want {
            parts.push(format!("asks for {want}"));
        }
        if !self.avoid.is_empty() {
            parts.push(format!("rules out {}", list(&self.avoid)));
        }
        if !self.unclear.is_empty() {
            parts.push(format!("names several ({}), so none is taken", list(&self.unclear)));
        }
        (!parts.is_empty()).then(|| format!("your message {}", parts.join(" and ")))
    }
}

/// The message without what the person did not say as an instruction: fenced and inline
/// code, quoted text, pasted blocks and quoted lines. Each leaves a placeholder word, so
/// the words around it do not join into a phrase.
fn prose(message: &str) -> String {
    let mut text = message.replace('’', "'").replace(['“', '”'], "\"");
    while let Some(start) = text.find("<pasted_content") {
        let end = text[start..]
            .find("</pasted_content")
            .and_then(|close| text[start + close..].find('>').map(|gt| start + close + gt + 1))
            .unwrap_or(text.len());
        text.replace_range(start..end, "\n_\n");
    }
    for (mark, placeholder) in [("```", "\n_\n"), ("`", " _ "), ("\"", " _ ")] {
        let mut parts = text.split(mark);
        let mut out = parts.next().unwrap_or_default().to_string();
        while let Some(inside) = parts.next() {
            match parts.next() {
                Some(after) => {
                    out.push_str(placeholder);
                    out.push_str(after);
                }
                None if mark == "```" => out.push_str(placeholder),
                None => {
                    out.push(' ');
                    out.push_str(inside);
                }
            }
        }
        text = out;
    }
    text.lines().filter(|l| !l.trim_start().starts_with('>')).collect::<Vec<_>>().join("\n")
}

/// Lowercase words per sentence; a comma, colon or dash is a word of its own (`,`).
fn sentences(text: &str) -> Vec<Vec<String>> {
    let mut all = Vec::new();
    let mut current: Vec<String> = Vec::new();
    for line in text.lines() {
        for raw in line.split_whitespace() {
            let word = raw.trim_start_matches(['(', '[', '*', '_']).to_lowercase();
            let core = word.trim_end_matches([')', ']', '*', '.', ',', ':', ';', '!', '?']);
            let tail = &word[core.len()..];
            if core == "-" || core == "—" {
                current.push(",".into());
            } else if !core.is_empty() {
                current.push(core.to_string());
            } else if raw.starts_with('_') {
                current.push("_".into());
            }
            if tail.contains(['.', '!', '?', ';']) {
                all.push(std::mem::take(&mut current));
            } else if tail.contains([',', ':']) {
                current.push(",".into());
            }
        }
        all.push(std::mem::take(&mut current));
    }
    all.retain(|s| !s.is_empty());
    all
}

/// Words that may come before an instruction without changing it.
const FILLERS: [&str; 17] = [
    "please", "pls", "kindly", "and", "but", "then", "so", "also", "just", "can", "could", "would", "you", "now", "ok", "okay",
    "hey",
];
/// Words after which a new clause may start.
const JOINERS: [&str; 6] = [",", "and", "but", "then", "please", "pls"];
/// A sentence starting with one of these asks about something, so how it ends is no order.
const QUESTIONS: [&str; 12] = ["what", "why", "how", "is", "are", "does", "do", "did", "which", "who", "where", "when"];
/// Words that make a closing `with opus` part of the work ("replace sonnet with opus") or
/// deny it ("never answer with opus").
const NOT_AN_ORDER: [&str; 11] =
    ["don't", "dont", "not", "never", "replace", "swap", "rename", "compare", "change", "update", "migrate"];
/// Words before `using` that make it a description ("we are using codex").
const DESCRIBING: [&str; 18] = [
    "i", "i'm", "im", "am", "are", "is", "we", "we're", "they", "was", "were", "been", "started", "keep", "by", "when", "after",
    "before",
];

/// Every `(target, wanted)` one sentence asks for.
fn directives(words: &[String]) -> Vec<(Pin, bool)> {
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let mut found = Vec::new();
    for start in 0..words.len() {
        if start != 0 && !JOINERS.contains(&words[start - 1]) {
            continue;
        }
        let mut at = start;
        while words.get(at).is_some_and(|w| FILLERS.contains(w)) {
            at += 1;
        }
        if let Some(rest) = negation(&words[at..]) {
            found.extend(ruled_out(rest).into_iter().map(|p| (p, false)));
        } else if let Some(pins) = order(&words[at..]) {
            found.extend(pins.into_iter().map(|p| (p, true)));
        }
    }
    if !words.first().is_some_and(|w| QUESTIONS.contains(w)) {
        found.extend(ending(&words));
    }
    found
}

/// The words after `prefix`, when `words` start with it.
fn after<'a, 'w>(words: &'a [&'w str], prefix: &str) -> Option<&'a [&'w str]> {
    let mut rest = words;
    for part in prefix.split(' ') {
        rest = rest.split_first().filter(|(w, _)| **w == part)?.1;
    }
    Some(rest)
}

/// What follows "don't use", "avoid" and the like.
fn negation<'a, 'w>(words: &'a [&'w str]) -> Option<&'a [&'w str]> {
    let denied = ["don't", "dont", "do not", "never"];
    let verbs = ["use", "route to", "route this to", "route it to", "switch to", "ask", "send this to", "send it to"];
    for no in denied {
        if let Some(rest) = after(words, no) {
            return verbs.iter().find_map(|v| after(rest, v));
        }
    }
    ["avoid using", "avoid", "stop using", "without using", "not using", "not", "no"].iter().find_map(|p| after(words, p))
}

/// The targets of a negation: "codex", "codex or grok". Nothing when the words go on to say
/// something else ("avoid claude specific code").
fn ruled_out(mut words: &[&str]) -> Vec<Pin> {
    let mut pins = Vec::new();
    while let Some((pin, rest)) = target(words) {
        pins.push(pin);
        words = rest;
        match words.split_first() {
            Some((&("or" | "nor" | "and" | ","), more)) if target(more).is_some() => words = more,
            _ => break,
        }
    }
    if ends_instruction(words) { pins } else { Vec::new() }
}

/// Whether the words after a target leave the phrase an instruction about routing.
fn ends_instruction(rest: &[&str]) -> bool {
    match rest {
        [] => true,
        ["for" | "on", next, ..] => ["this", "that", "it"].contains(next),
        [next, ..] => [",", "to", "and", "but", "please", "pls", "instead", "this", "only", "now", "here"].contains(next),
    }
}

/// An instruction at the start of a clause: "use opus", "ask codex to ...", "with grok, ...".
fn order(words: &[&str]) -> Option<Vec<Pin>> {
    const VERBS: [&str; 16] = [
        "use", "using", "ask", "route to", "route this to", "route it to", "route that to", "reroute to", "switch to",
        "send this to", "send it to", "hand this to", "hand this off to", "delegate this to", "run this on", "run this with",
    ];
    if let Some(rest) = VERBS.iter().find_map(|v| after(words, v)) {
        let (mut pin, mut rest) = target(rest)?;
        let mut pins = Vec::new();
        while let Some((next, more)) = rest.split_first().filter(|(w, _)| matches!(**w, "and" | "or")).and_then(|(_, r)| target(r)) {
            pins.push(std::mem::replace(&mut pin, next));
            rest = more;
        }
        pins.push(pin);
        let asking = words[0] == "ask" && rest.first().is_some_and(|w| ["about", "why", "what", "how", "whether", "if"].contains(w));
        return (asking || ends_instruction(rest)).then_some(pins);
    }
    if let Some(rest) = ["let", "have"].iter().find_map(|v| after(words, v)) {
        let (pin, rest) = target(rest)?;
        let does = ["handle", "do", "take", "review", "answer", "fix", "check", "write", "implement", "look"];
        return rest.first().is_some_and(|w| does.contains(w)).then(|| vec![pin]);
    }
    let rest = ["with", "via", "on"].iter().find_map(|v| after(words, v))?;
    let (pin, rest) = target(rest)?;
    (rest.first() == Some(&",")).then(|| vec![pin])
}

/// An instruction that ends a sentence: "... using codex", "... with opus", "... on the codex
/// model". `with` and `on` also end plain descriptions, so for a bare provider they need
/// "model" or "for this" to count.
fn ending(words: &[&str]) -> Option<(Pin, bool)> {
    for at in (1..words.len()).rev() {
        let preposition = words[at];
        if !["using", "via", "with", "on"].contains(&preposition) {
            continue;
        }
        let Some((pin, rest)) = target(&words[at + 1..]) else { continue };
        let tail = rest.join(" ");
        let closing = ["", "please", "pls", "instead", "only", "for this", "for this one", "for this task", "this time", ", please"];
        if !closing.contains(&tail.as_str()) {
            return None;
        }
        let before = words[at - 1];
        let clause = words[..at].rsplit(|w| [",", "and", "but", "then"].contains(w)).next().unwrap_or_default();
        if clause.iter().any(|w| NOT_AN_ORDER.contains(w)) {
            return None;
        }
        match before {
            "without" => return Some((pin, false)),
            "not" => return None,
            _ => {}
        }
        let said_model = words.last() == Some(&"model") || words[at + 1..].contains(&"model");
        let direct = match preposition {
            "using" => !DESCRIBING.contains(&before),
            "via" => true,
            _ => matches!(pin, Pin::Model(..)) || said_model || tail.starts_with("for this") || tail == "this time",
        };
        return direct.then_some((pin, true));
    }
    None
}

/// The provider or model named at the start of `words`, and what follows it.
fn target<'a, 'w>(words: &'a [&'w str]) -> Option<(Pin, &'a [&'w str])> {
    let words = after(words, "the").unwrap_or(words);
    let (first, mut rest) = words.split_first()?;
    let model = |spec: &ModelSpec| Pin::Model(spec.provider, spec.id.to_string());
    let provider: Option<ProviderId> = match *first {
        "gpt" | "openai" => Some(ProviderId::Codex),
        name => name.parse().ok(),
    };
    let pin = if let Some(provider) = provider {
        match rest.first().and_then(|next| {
            find(provider, next)
                .map(|spec| (spec, true))
                .or_else(|| in_family(provider, next).map(|spec| (spec, false)))
        }) {
            Some((spec, exact)) => {
                rest = if exact { &rest[1..] } else { version(&rest[1..], spec)? };
                model(spec)
            }
            None => Pin::Provider(provider),
        }
    } else if let Some(spec) = models().iter().find(|m| m.id == *first) {
        model(spec)
    } else if first.contains(':') {
        Pin::parse(first).ok()?
    } else {
        let spec = in_family(ProviderId::Claude, first)?;
        rest = version(rest, spec)?;
        model(spec)
    };
    let rest = ["model", "provider"].iter().find_map(|noun| after(rest, noun)).unwrap_or(rest);
    Some((pin, rest))
}

/// The provider's model of this family: `opus` in `claude-opus-5-5`, `sol` in `gpt-6.1-sol`.
fn in_family(provider: ProviderId, family: &str) -> Option<&'static ModelSpec> {
    if family == "claude" || family == "gpt" || !family.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    models().iter().find(|m| m.provider == provider && m.id.split('-').any(|part| part == family))
}

/// Step over a version after a family name ("opus 5.5"). `None` when it names a version the
/// catalog does not have: another model must not answer for it.
fn version<'a, 'w>(words: &'a [&'w str], spec: &ModelSpec) -> Option<&'a [&'w str]> {
    match words.split_first() {
        Some((v, rest)) if v.starts_with(|c: char| c.is_ascii_digit()) => {
            let dashed = v.replace('.', "-");
            (spec.id.contains(&format!("-{dashed}-")) || spec.id.ends_with(&format!("-{dashed}"))).then_some(rest)
        }
        _ => Some(words),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ProviderId::{Claude, Codex, DeepSeek, Gemini, Grok};

    fn model(p: ProviderId, id: &str) -> Pin {
        Pin::Model(p, id.into())
    }

    #[test]
    fn instructions_name_the_target() {
        let opus = model(Claude, "claude-opus-5-5");
        for (prompt, pin) in [
            ("use claude", Pin::Provider(Claude)),
            ("Use Codex to review this diff", Pin::Provider(Codex)),
            ("please route this to codex", Pin::Provider(Codex)),
            ("can you ask grok about the flaky test", Pin::Provider(Grok)),
            ("fix the login bug and use opus", opus.clone()),
            ("fix the login bug, switch to opus", opus.clone()),
            ("with opus: redesign the cache", opus.clone()),
            ("redesign the cache with opus", opus.clone()),
            ("redesign the cache with Opus 5.5.", opus.clone()),
            ("fix this bug using codex", Pin::Provider(Codex)),
            ("explain it with the codex model", Pin::Provider(Codex)),
            ("answer this on deepseek for this one", Pin::Provider(DeepSeek)),
            ("let codex handle the migration", Pin::Provider(Codex)),
            ("use gpt sol for this", model(Codex, "gpt-6.2-sol")),
            ("use gpt-6.1-terra", model(Codex, "gpt-6.1-terra")),
            ("use codex:gpt-6-luna please", model(Codex, "gpt-6-luna")),
            ("use antigravity neon", model(Gemini, "gemini-4-neon-high")),
            ("use antigravity gemini-4-hydrogen-low", model(Gemini, "gemini-4-hydrogen-low")),
            ("use grok-4.6", model(Grok, "grok-4.6")),
            ("use claude opus", opus.clone()),
            ("don't touch the tests, fix it with opus", opus.clone()),
            ("no, use opus", opus.clone()),
            ("Add a test. Use sonnet.", model(Claude, "claude-sonnet-5-5")),
        ] {
            assert_eq!(PromptRoute::read(prompt).want, Some(pin), "{prompt}");
        }
    }

    #[test]
    fn mentions_are_not_instructions() {
        for prompt in [
            "fix the integration with claude",
            "why does the codex adapter time out?",
            "how do I use codex",
            "what is wrong with opus",
            "add a test for the claude backend",
            "use claude's output format in the parser",
            "use codex output as the fixture",
            "the tests fail when using codex",
            "we are using claude",
            "the log says \"use codex\" and then stops",
            "run `use opus` in the shell",
            "```\nuse codex\n```",
            "> use codex\nwhat did they mean",
            "<pasted_content id=\"1\">\nuse codex\n</pasted_content id=\"1\">\nsummarise this",
            "use opus 4.1",
            "use sol to name the variable",
            "replace sonnet with opus",
            "compare the answers of sonnet with opus",
            "never answer with opus",
            "avoid claude specific code",
            "make /model accept codex",
        ] {
            assert_eq!(PromptRoute::read(prompt), PromptRoute::default(), "{prompt}");
        }
    }

    #[test]
    fn a_target_can_be_ruled_out() {
        for prompt in ["don't use codex", "fix it but do not use codex", "Don’t route this to codex.", "avoid codex for this", "fix the bug without using codex"] {
            let route = PromptRoute::read(prompt);
            assert_eq!((route.want, route.avoid), (None, vec![Pin::Provider(Codex)]), "{prompt}");
        }
        assert_eq!(PromptRoute::read("never use codex or grok").avoid, [Pin::Provider(Codex), Pin::Provider(Grok)]);
        let both = PromptRoute::read("use claude, not codex");
        assert_eq!((both.want, both.avoid), (Some(Pin::Provider(Claude)), vec![Pin::Provider(Codex)]));
        let opus = PromptRoute::read("don't use opus");
        assert!(opus.rules_out(Claude, "claude-opus-5-5") && !opus.rules_out(Claude, "claude-sonnet-5-5"));
    }

    #[test]
    fn several_targets_take_none_and_the_later_word_wins() {
        let two = PromptRoute::read("use claude and codex to compare");
        assert_eq!((two.want, two.unclear.len()), (None, 2));
        let changed = PromptRoute::read("use codex. actually, don't use codex");
        assert_eq!((changed.want, changed.avoid), (None, vec![Pin::Provider(Codex)]));
    }

    #[test]
    fn the_standing_pin_gives_way_only_when_the_message_says_so() {
        let codex = Pin::Provider(Codex);
        assert_eq!(PromptRoute::read("fix it").replaces(&codex), None);
        assert_eq!(PromptRoute::read("don't use grok").replaces(&codex), None);
        assert_eq!(PromptRoute::read("don't use codex").replaces(&codex), Some(Pin::Auto));
        assert_eq!(PromptRoute::read("use claude").replaces(&codex), Some(Pin::Provider(Claude)));
        assert_eq!(PromptRoute::read("use codex").replaces(&model(Codex, "gpt-6-luna")), None);
    }
}
