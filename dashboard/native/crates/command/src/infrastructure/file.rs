//! `keymap.json`, in GPUI's keymap shape: a list of sections, each with a key context and
//! the keys it changes. A key mapped to a command name binds it; a key mapped to `null`
//! frees a default. `secondary-` is Mod, so one file works on all three systems.
//!
//! ```json
//! [{ "context": "Agents", "bindings": { "j": null, "n": "agents::SelectNext" } }]
//! ```

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::application::ports::{KeymapStore, Loaded};
use crate::domain::keymap::Keymap;
use crate::domain::platform::Platform;
use crate::domain::stroke::Stroke;

/// What a key does in the file: a command's name, or something GPUI's own keymap allows that
/// Flashboard does not use (a command with data).
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Target {
    Action(String),
    Other(serde::de::IgnoredAny),
}

impl Serialize for Target {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Action(action) => serializer.serialize_str(action),
            Self::Other(_) => serializer.serialize_unit(),
        }
    }
}

/// One section of the file.
#[derive(Debug, Deserialize, Serialize)]
struct Section {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    context: Option<String>,
    bindings: BTreeMap<String, Option<Target>>,
}

/// Reads `text` over the defaults of `platform`. A broken file leaves the defaults and says
/// so; a broken line leaves the rest.
pub fn parse(text: &str, platform: Platform) -> Loaded {
    let mut keymap = Keymap::defaults(platform);
    let mut problems = Vec::new();
    let sections: Vec<Section> = match serde_json::from_str(text) {
        Ok(sections) => sections,
        Err(error) => {
            problems.push(format!("keymap.json is not a list of sections: {error}"));
            return Loaded { keymap, problems };
        }
    };
    for section in sections {
        let context = section.context.as_deref().filter(|context| !context.is_empty());
        for (keys, target) in section.bindings {
            let Ok(stroke) = Stroke::parse(&keys) else {
                problems.push(format!("\"{keys}\" is not a key."));
                continue;
            };
            match target {
                None => keymap.unbind_stroke(context, &stroke),
                Some(Target::Action(action)) => {
                    if !keymap.bind(&action, context, stroke) {
                        problems.push(format!("\"{action}\" is not a command here ({keys})."));
                    }
                }
                Some(Target::Other(_)) => problems.push(format!("{keys} takes a command name.")),
            }
        }
    }
    Loaded { keymap, problems }
}

/// `keymap`'s changes from the defaults as the file's text.
pub fn render(keymap: &Keymap) -> String {
    let changes = keymap.changes();
    let mut sections: BTreeMap<Option<&str>, BTreeMap<String, Option<Target>>> = BTreeMap::new();
    for binding in &changes.removed {
        sections.entry(binding.context).or_default().insert(binding.stroke.text(), None);
    }
    for binding in &changes.added {
        sections.entry(binding.context).or_default().insert(binding.stroke.text(), Some(Target::Action(binding.action.to_owned())));
    }
    let sections: Vec<Section> =
        sections.into_iter().map(|(context, bindings)| Section { context: context.map(str::to_owned), bindings }).collect();
    let mut text = serde_json::to_string_pretty(&sections).unwrap_or_else(|_| "[]".to_owned());
    text.push('\n');
    text
}

/// The keymap in a file on disk.
pub struct KeymapFile {
    path: PathBuf,
    platform: Platform,
}

impl KeymapFile {
    /// The keymap kept at `path` (it need not exist), for `platform`.
    pub fn new(path: PathBuf, platform: Platform) -> Self {
        Self { path, platform }
    }

    /// Where the file is.
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }
}

impl KeymapStore for KeymapFile {
    fn load(&self) -> Loaded {
        match std::fs::read_to_string(&self.path) {
            Ok(text) => parse(&text, self.platform),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Loaded { keymap: Keymap::defaults(self.platform), problems: Vec::new() },
            Err(error) => Loaded { keymap: Keymap::defaults(self.platform), problems: vec![format!("keymap.json could not be read: {error}")] },
        }
    }

    fn save(&self, keymap: &Keymap) -> std::io::Result<()> {
        if keymap.changes().is_empty() {
            return match std::fs::remove_file(&self.path) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
                _ => Ok(()),
            };
        }
        let temporary = self.path.with_extension("json.tmp");
        std::fs::write(&temporary, render(keymap))?;
        std::fs::rename(&temporary, &self.path)
    }

    fn stamp(&self) -> Option<u128> {
        let modified = std::fs::metadata(&self.path).ok()?.modified().ok()?;
        modified.duration_since(std::time::UNIX_EPOCH).ok().map(|since| since.as_nanos())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::catalog::id;

    const LINUX: Platform = Platform::Linux;

    #[test]
    fn no_file_means_the_defaults() {
        let loaded = KeymapFile::new(std::env::temp_dir().join("flashboard-no-such-keymap.json"), LINUX).load();
        assert!(loaded.problems.is_empty());
        assert!(loaded.keymap.changes().is_empty());
    }

    #[test]
    fn a_key_moved_in_the_file_is_moved_in_the_keymap() {
        let text = r#"[{ "bindings": { "secondary-k": null, "secondary-shift-p": "command::OpenPalette" } }]"#;
        let loaded = parse(text, LINUX);
        assert!(loaded.problems.is_empty(), "{:?}", loaded.problems);
        assert_eq!(loaded.keymap.hint(id::PALETTE).as_deref(), Some("Ctrl Shift P"));
    }

    #[test]
    fn a_context_section_changes_that_contexts_keys() {
        let text = r#"[{ "context": "Agents", "bindings": { "j": null, "n": "agents::SelectNext" } }]"#;
        let loaded = parse(text, LINUX);
        let keys: Vec<String> = loaded.keymap.of("agents::SelectNext").map(|b| b.stroke.text()).collect();
        assert_eq!(keys, ["down", "n"]);
    }

    #[test]
    fn a_bad_line_is_reported_and_the_rest_is_kept() {
        let text = r#"[{ "bindings": { "hyper-k": "command::OpenPalette", "secondary-q": "nothing::Here", "secondary-shift-r": "flashboard::RefreshUsage" } }]"#;
        let loaded = parse(text, LINUX);
        assert_eq!(loaded.problems.len(), 2);
        assert_eq!(loaded.keymap.hint(id::REFRESH).as_deref(), Some("Ctrl R"), "the first key stays first");
        assert!(loaded.keymap.of(id::REFRESH).any(|b| b.stroke.text() == "secondary-shift-r"));
    }

    #[test]
    fn a_file_that_is_not_json_leaves_the_defaults_and_says_so() {
        let loaded = parse("{ nope", LINUX);
        assert_eq!(loaded.problems.len(), 1);
        assert!(loaded.keymap.changes().is_empty());
    }

    #[test]
    fn what_is_saved_loads_back_the_same() {
        let mut keymap = Keymap::defaults(LINUX);
        keymap.rebind(id::REFRESH, Some(Stroke::parse("secondary-shift-r").expect("a stroke")), false).expect("free");
        keymap.rebind(id::PALETTE, Some(Stroke::parse("secondary-j").expect("a stroke")), true).expect("taken");
        let text = render(&keymap);
        let back = parse(&text, LINUX);
        assert!(back.problems.is_empty(), "{:?}", back.problems);
        assert_eq!(back.keymap.changes(), keymap.changes());
        assert_eq!(render(&Keymap::defaults(LINUX)), "[]\n");
    }

    #[test]
    fn saving_the_defaults_removes_the_file() {
        let path = std::env::temp_dir().join(format!("flashboard-keymap-{}.json", std::process::id()));
        let file = KeymapFile::new(path.clone(), LINUX);
        let mut keymap = Keymap::defaults(LINUX);
        keymap.rebind(id::REFRESH, Some(Stroke::parse("secondary-shift-r").expect("a stroke")), false).expect("free");
        file.save(&keymap).expect("saved");
        assert!(file.stamp().is_some());
        file.save(&Keymap::defaults(LINUX)).expect("removed");
        assert!(file.stamp().is_none());
    }
}
