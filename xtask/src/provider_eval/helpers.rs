//! Small pure helpers: JSONL reading, provider specs, stable hashing, an insertion-ordered map.

use std::collections::HashMap;
use std::hash::Hash;
use std::path::Path;

use serde_json::Value;
use sha2::{Digest, Sha256};

use super::config::{BASELINE_PREFIX, PROVIDERS, TASK_MAP};

/// Rows of a JSON Lines file; a missing file or a broken line is skipped.
pub fn read_jsonl(path: &Path) -> Vec<Value> {
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    text.lines().filter_map(|line| serde_json::from_str(line).ok()).collect()
}

/// `codex:gpt-6.1-sol` becomes `("codex", "gpt-6.1-sol")`.
pub fn parse_spec(spec: &str) -> Result<(String, String), String> {
    let (provider, model) = spec.split_once(':').unwrap_or((spec, ""));
    if model.is_empty() || !PROVIDERS.contains(&provider) {
        return Err(format!("bad provider spec {spec:?}: want <{}>:<model>", PROVIDERS.join("|")));
    }
    Ok((provider.to_string(), model.to_string()))
}

/// Provider a candidate belongs to; baselines are Claude answers.
pub fn provider_of(candidate: &str) -> &str {
    if candidate.starts_with(BASELINE_PREFIX) {
        "claude"
    } else {
        candidate.split(':').next().unwrap_or(candidate)
    }
}

/// A 64-bit integer from the SHA-256 of the parts joined with colons.
pub fn stable_int(parts: &[&str]) -> u64 {
    let digest = Sha256::digest(parts.join(":").as_bytes());
    digest[..8].iter().fold(0u64, |acc, b| (acc << 8) | u64::from(*b))
}

pub fn task_type_of(category: &str) -> Option<&'static str> {
    TASK_MAP.iter().find(|(c, _)| *c == category).map(|(_, t)| *t)
}

/// A map that remembers the order keys were first inserted in, as a Python dict does.
pub struct OrdMap<K, V> {
    keys: Vec<K>,
    vals: Vec<V>,
    index: HashMap<K, usize>,
}

impl<K: Hash + Eq + Clone, V> Default for OrdMap<K, V> {
    fn default() -> Self {
        OrdMap { keys: Vec::new(), vals: Vec::new(), index: HashMap::new() }
    }
}

impl<K: Hash + Eq + Clone, V> OrdMap<K, V> {
    pub fn new() -> Self {
        Self::default()
    }

    /// The value of `key`, inserting `make()` first when absent (a `defaultdict` lookup).
    pub fn entry(&mut self, key: K, make: impl FnOnce() -> V) -> &mut V {
        let at = match self.index.get(&key) {
            Some(&at) => at,
            None => {
                self.keys.push(key.clone());
                self.vals.push(make());
                self.index.insert(key, self.vals.len() - 1);
                self.vals.len() - 1
            }
        };
        &mut self.vals[at]
    }

    /// `map[key] = value`: a new key goes last, an old one keeps its place.
    pub fn insert(&mut self, key: K, value: V) {
        match self.index.get(&key) {
            Some(&at) => self.vals[at] = value,
            None => {
                self.keys.push(key.clone());
                self.vals.push(value);
                self.index.insert(key, self.vals.len() - 1);
            }
        }
    }

    pub fn get(&self, key: &K) -> Option<&V> {
        self.index.get(key).map(|&at| &self.vals[at])
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.keys.iter().zip(self.vals.iter())
    }

    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.vals.iter()
    }
}
