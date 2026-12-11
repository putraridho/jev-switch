//! The keymap: what every command is bound to now. Built from the catalog's defaults and the
//! person's changes; answers the hints in buttons and the palette, finds clashes, and refuses
//! the keys a system keeps for itself.

use super::catalog::{self, Def, CATALOG};
use super::platform::Platform;
use super::reserved;
use super::stroke::Stroke;

/// One key bound to one command in one context.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Binding {
    /// The GPUI action's name.
    pub action: &'static str,
    /// The key context it lives in; `None` is every screen.
    pub context: Option<&'static str>,
    /// The key.
    pub stroke: Stroke,
    /// Whether it is a single key, which the switch turns off.
    pub single: bool,
}

impl Binding {
    /// The key-context predicate GPUI binds it under: its context, and for a single key
    /// also "not while a letter is being typed".
    pub fn predicate(&self) -> Option<String> {
        let typing = || catalog::TYPING.iter().map(|context| format!("!{context}")).collect::<Vec<_>>().join(" && ");
        match (self.context, self.single) {
            (context, false) => context.map(str::to_owned),
            (Some(context), true) => Some(format!("{context} && {}", typing())),
            (None, true) => Some(typing()),
        }
    }
}

/// Why a key could not be given to a command.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Refusal {
    /// The system keeps it, for this feature.
    Reserved(&'static str),
    /// Another command has it in a context that overlaps.
    Clash(&'static Def),
    /// An everywhere command needs a modifier, so it works while typing.
    NeedsModifier,
    /// The command is not in the catalog.
    Unknown,
}

impl Refusal {
    /// The sentence Settings › Keyboard shows.
    pub fn words(&self, stroke: &Stroke, platform: Platform) -> String {
        let keys = stroke.inline(platform);
        match self {
            Self::Reserved(owner) => format!("{keys} is kept for {owner}."),
            Self::Clash(def) => format!("{keys} already does \"{}\".", def.title),
            Self::NeedsModifier => format!("{keys} would stop working while you type: add Mod or Alt."),
            Self::Unknown => format!("{keys} has no command to go to."),
        }
    }
}

/// What every command is bound to.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Keymap {
    bindings: Vec<Binding>,
    platform: Platform,
}

impl Keymap {
    /// The catalog's defaults for `platform`.
    pub fn defaults(platform: Platform) -> Self {
        let mut bindings = Vec::new();
        for def in CATALOG {
            for text in def.keys_for(platform.is_mac()) {
                bindings.extend(bind(def, text, false));
            }
            for text in def.singles {
                bindings.extend(bind(def, text, true));
            }
        }
        Self { bindings, platform }
    }

    /// The system the keys are for.
    pub fn platform(&self) -> Platform {
        self.platform
    }

    /// Every binding, defaults first.
    pub fn bindings(&self) -> &[Binding] {
        &self.bindings
    }

    /// What `action` is bound to.
    pub fn of<'a>(&'a self, action: &'a str) -> impl Iterator<Item = &'a Binding> + 'a {
        self.bindings.iter().filter(move |binding| binding.action == action)
    }

    /// The hint for `action`: its first key, `⌘J` or `Ctrl J`; `None` when unbound.
    pub fn hint(&self, action: &str) -> Option<String> {
        let first = self.of(action).find(|b| !b.single).or_else(|| self.of(action).next())?;
        Some(first.stroke.inline(self.platform))
    }

    /// Every hint for `action` that is on, joined as the buttons draw them ("3 · Esc"): single
    /// keys first (they are what a card's buttons name), then the keys that always work.
    pub fn hints(&self, action: &str, singles_on: bool) -> Option<String> {
        let mut found: Vec<&Binding> = self.of(action).filter(|b| singles_on || !b.single).collect();
        found.sort_by_key(|b| !b.single);
        (!found.is_empty()).then(|| found.iter().map(|b| b.stroke.inline(self.platform)).collect::<Vec<_>>().join(" · "))
    }

    /// Adds `stroke` for `action` (as read from the file); a command the catalog does not
    /// know is ignored. Replaces what `stroke` did in the same context.
    pub fn bind(&mut self, action: &str, context: Option<&str>, stroke: Stroke) -> bool {
        let Some(def) = catalog::find(action) else {
            return false;
        };
        if context != def.context {
            return false;
        }
        self.unbind_stroke(def.context, &stroke);
        self.bindings.push(Binding { action: def.action, context: def.context, single: stroke.is_single(), stroke });
        true
    }

    /// Takes `stroke` away in `context`.
    pub fn unbind_stroke(&mut self, context: Option<&str>, stroke: &Stroke) {
        self.bindings.retain(|b| !(b.context == context && b.stroke == *stroke));
    }

    /// Whether two contexts can both be live for one key press: every screen overlaps all.
    fn overlaps(a: Option<&str>, b: Option<&str>) -> bool {
        a.is_none() || b.is_none() || a == b
    }

    /// The other command that has `stroke` in a context that overlaps `def`'s.
    pub fn clash(&self, def: &Def, stroke: &Stroke) -> Option<&'static Def> {
        self.bindings
            .iter()
            .find(|b| b.action != def.action && b.stroke == *stroke && Self::overlaps(b.context, def.context))
            .and_then(|b| catalog::find(b.action))
    }

    /// Why `stroke` may not be `action`'s key, or `None` when it may.
    pub fn refusal(&self, action: &str, stroke: &Stroke) -> Option<Refusal> {
        let def = catalog::find(action)?;
        if let Some(owner) = reserved::owner(stroke, self.platform) {
            return Some(Refusal::Reserved(owner));
        }
        if def.group == catalog::Group::Everywhere && !stroke.has_modifier() && !stroke.key.starts_with('f') {
            return Some(Refusal::NeedsModifier);
        }
        self.clash(def, stroke).map(Refusal::Clash)
    }

    /// Makes `stroke` `action`'s key in place of the keys it had (single-key alternatives
    /// stay), taking it from the command that had it when `take` says so. `None` leaves the
    /// command with no key of its own.
    pub fn rebind(&mut self, action: &str, stroke: Option<Stroke>, take: bool) -> Result<(), Refusal> {
        let def = catalog::find(action).ok_or(Refusal::Unknown)?;
        if let Some(stroke) = &stroke {
            match self.refusal(action, stroke) {
                Some(Refusal::Clash(_)) if take => self.unbind_stroke(def.context, stroke),
                Some(refusal) => return Err(refusal),
                None => {}
            }
        }
        self.bindings.retain(|b| !(b.action == action && !b.single));
        if let Some(stroke) = stroke {
            self.bindings.push(Binding { action: def.action, context: def.context, single: stroke.is_single(), stroke });
        }
        Ok(())
    }

    /// Puts `action` back on its default keys.
    pub fn reset(&mut self, action: &str) {
        self.bindings.retain(|b| b.action != action);
        let defaults = Self::defaults(self.platform);
        self.bindings.extend(defaults.bindings.into_iter().filter(|b| b.action == action));
    }

    /// Whether `action` is on other keys than its defaults.
    pub fn changed(&self, action: &str) -> bool {
        let defaults = Self::defaults(self.platform);
        let strokes = |keymap: &Self| {
            let mut all: Vec<String> = keymap.of(action).map(|b| b.stroke.text()).collect();
            all.sort();
            all
        };
        strokes(self) != strokes(&defaults)
    }

    /// What differs from the defaults, as the keymap file keeps it: the default keys taken
    /// away and the new ones, by context.
    pub fn changes(&self) -> Changes {
        let defaults = Self::defaults(self.platform);
        let mut removed: Vec<Binding> = defaults.bindings.iter().filter(|d| !self.bindings.contains(d)).cloned().collect();
        let mut added: Vec<Binding> = self.bindings.iter().filter(|b| !defaults.bindings.contains(b)).cloned().collect();
        let order = |b: &Binding| (b.context, b.action, b.stroke.text());
        removed.sort_by_key(order);
        added.sort_by_key(order);
        Changes { removed, added }
    }
}

/// How a keymap differs from the defaults.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Changes {
    /// Default bindings taken away.
    pub removed: Vec<Binding>,
    /// Bindings added.
    pub added: Vec<Binding>,
}

impl Changes {
    /// Whether the keymap is the defaults.
    pub fn is_empty(&self) -> bool {
        self.removed.is_empty() && self.added.is_empty()
    }
}

fn bind(def: &'static Def, text: &str, single: bool) -> Option<Binding> {
    Some(Binding { action: def.action, context: def.context, stroke: Stroke::parse(text).ok()?, single })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Platform; 3] = [Platform::Mac, Platform::Windows, Platform::Linux];

    #[test]
    fn a_single_key_pauses_while_typing() {
        let keymap = Keymap::defaults(Platform::Linux);
        let j = keymap.of("agents::SelectNext").find(|b| b.single).expect("J");
        assert_eq!(j.predicate().as_deref(), Some("Agents && !WaffleField && !WaffleArea && !ReplyBox"));
        let down = keymap.of("agents::SelectNext").find(|b| !b.single).expect("down");
        assert_eq!(down.predicate().as_deref(), Some("Agents"));
        let palette = keymap.of(catalog::id::PALETTE).next().expect("Mod K");
        assert_eq!(palette.predicate(), None, "works while typing");
    }

    #[test]
    fn every_catalog_key_reads() {
        for def in CATALOG {
            for text in def.keys.iter().chain(def.mac.into_iter().flatten()).chain(def.singles) {
                assert!(Stroke::parse(text).is_ok(), "{} has {text}", def.action);
            }
        }
    }

    #[test]
    fn no_two_commands_share_a_key_where_their_contexts_overlap() {
        for platform in ALL {
            let keymap = Keymap::defaults(platform);
            for a in keymap.bindings() {
                for b in keymap.bindings() {
                    if a.action != b.action && a.stroke == b.stroke {
                        assert!(!Keymap::overlaps(a.context, b.context), "{} and {} share {} on {platform:?}", a.action, b.action, a.stroke.text());
                    }
                }
            }
        }
    }

    #[test]
    fn no_default_is_a_key_the_system_keeps() {
        for platform in ALL {
            for b in Keymap::defaults(platform).bindings() {
                assert_eq!(reserved::owner(&b.stroke, platform), None, "{} on {platform:?}: {}", b.action, b.stroke.text());
            }
        }
    }

    #[test]
    fn the_hint_is_the_first_key_in_the_platforms_words() {
        let keymap = Keymap::defaults(Platform::Mac);
        assert_eq!(keymap.hint(catalog::id::NEXT_WAITING).as_deref(), Some("⌘J"));
        assert_eq!(keymap.hint("flashboard::Back").as_deref(), Some("⌘["));
        let keymap = Keymap::defaults(Platform::Linux);
        assert_eq!(keymap.hint(catalog::id::NEXT_WAITING).as_deref(), Some("Ctrl J"));
        assert_eq!(keymap.hint("flashboard::Back").as_deref(), Some("Alt ←"));
        assert_eq!(keymap.hint("nothing"), None);
    }

    #[test]
    fn a_card_button_names_its_single_key_then_its_other_key() {
        let keymap = Keymap::defaults(Platform::Linux);
        assert_eq!(keymap.hints(catalog::id::DENY, true).as_deref(), Some("3 · Esc"));
        assert_eq!(keymap.hints(catalog::id::DENY, false).as_deref(), Some("Esc"), "the switch hides the digit");
        assert_eq!(keymap.hints(catalog::id::ALLOW, false), None);
    }

    #[test]
    fn a_key_another_command_has_is_a_clash_and_can_be_taken() {
        let mut keymap = Keymap::defaults(Platform::Linux);
        let stroke = Stroke::parse("secondary-j").expect("a stroke");
        let refusal = keymap.rebind(catalog::id::PALETTE, Some(stroke.clone()), false).expect_err("a clash");
        assert!(matches!(refusal, Refusal::Clash(def) if def.action == catalog::id::NEXT_WAITING));
        keymap.rebind(catalog::id::PALETTE, Some(stroke), true).expect("taken");
        assert_eq!(keymap.hint(catalog::id::PALETTE).as_deref(), Some("Ctrl J"));
        assert_eq!(keymap.hint(catalog::id::NEXT_WAITING), None, "unbound there");
        assert!(keymap.changed(catalog::id::PALETTE));
    }

    #[test]
    fn what_a_system_keeps_is_refused_with_its_owner() {
        let mac = Keymap::defaults(Platform::Mac);
        let quit = Stroke::parse("secondary-q").expect("a stroke");
        assert!(matches!(mac.refusal(catalog::id::PALETTE, &quit), Some(Refusal::Reserved(owner)) if owner.contains("quitting")));
        let linux = Keymap::defaults(Platform::Linux);
        assert_eq!(linux.refusal(catalog::id::PALETTE, &quit), None, "Ctrl Q is free there");
    }

    #[test]
    fn an_everywhere_command_must_keep_a_modifier() {
        let keymap = Keymap::defaults(Platform::Linux);
        let plain = Stroke::parse("x").expect("a stroke");
        assert_eq!(keymap.refusal(catalog::id::PALETTE, &plain), Some(Refusal::NeedsModifier));
        assert_eq!(keymap.refusal("agents::SelectNext", &plain), None, "list keys may be single");
    }

    #[test]
    fn reset_puts_the_defaults_back_and_the_changes_say_what_moved() {
        let mut keymap = Keymap::defaults(Platform::Linux);
        assert!(keymap.changes().is_empty());
        keymap.rebind(catalog::id::REFRESH, Some(Stroke::parse("secondary-shift-y").expect("a stroke")), false).expect("free");
        let changes = keymap.changes();
        assert_eq!(changes.removed.len(), 1);
        assert_eq!(changes.added.len(), 1);
        keymap.reset(catalog::id::REFRESH);
        assert!(keymap.changes().is_empty());
        assert_eq!(keymap.of(catalog::id::REFRESH).count(), 2, "the key and its single");
    }
}
