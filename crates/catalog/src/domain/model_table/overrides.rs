use std::collections::HashMap;

use super::models::find;
use super::{ModelSpec, TaskType};
use jev_shared::{ProviderId, Verification, ALL_PROVIDERS};

/// User-supplied chains that replace the defaults for the task types they list, and the beta
/// providers the user lets automatic routing pick.
#[derive(Debug, Default)]
pub struct Overrides {
    chains: HashMap<TaskType, Vec<&'static ModelSpec>>,
    /// Beta providers opted in to automatic routing (`JEV_BETA_PROVIDERS`).
    beta: Vec<ProviderId>,
    /// Things that were ignored (unknown task, provider or model id), for the caller to show.
    pub notes: Vec<String>,
}

/// One item of a user's chain list, as read from the chains file.
#[derive(Debug, Clone, PartialEq)]
pub enum RawEntry {
    /// A string item, expected to read `<provider>:<model id>`.
    Ref(String),
    /// An item that is not a string; carries how to show it in the note.
    NotAString(String),
}

/// What the chains file gave for one task type.
#[derive(Debug, Clone, PartialEq)]
pub enum RawChain {
    List(Vec<RawEntry>),
    NotAList,
}

impl RawChain {
    /// A list of `<provider>:<model id>` strings.
    pub fn of(refs: &[&str]) -> Self {
        Self::List(refs.iter().map(|r| RawEntry::Ref((*r).to_string())).collect())
    }
}

impl Overrides {
    /// Turn what the chains file said, task type name to list, in file order, into overrides.
    /// Unknown task types, providers and model ids are skipped and reported in [`Overrides::notes`].
    pub fn from_raw(raw: Vec<(String, RawChain)>) -> Self {
        let mut out = Self::default();
        for (key, list) in raw {
            let Ok(task) = key.parse::<TaskType>() else {
                out.notes.push(format!("unknown task type `{key}` ignored"));
                continue;
            };
            let RawChain::List(items) = list else {
                out.notes.push(format!("`{key}` must be a list; ignored"));
                continue;
            };
            let mut chain = Vec::new();
            for item in items {
                match match item {
                    RawEntry::Ref(s) => parse_model_ref(&s),
                    RawEntry::NotAString(shown) => Err(format!("{shown} is not a string")),
                } {
                    Ok(spec) => chain.push(spec),
                    Err(e) => out.notes.push(format!("`{key}`: {e}; ignored")),
                }
            }
            out.chains.insert(task, chain);
        }
        out
    }

    /// Defaults plus one note: the setting could not be used.
    pub fn ignored(why: &str) -> Self {
        Self { notes: vec![format!("JEV_CHAINS ignored: {why}")], ..Self::default() }
    }

    /// Opt beta providers in to automatic routing. `setting` is a comma-separated provider list
    /// (`gemini,grok,deepseek`) or `all`; unknown names are skipped and reported in
    /// [`Overrides::notes`]. Unset or empty keeps automatic routing on verified providers only.
    pub fn with_beta(mut self, setting: Option<&str>) -> Self {
        let Some(setting) = setting.map(str::trim).filter(|s| !s.is_empty()) else {
            return self;
        };
        if setting.eq_ignore_ascii_case("all") {
            self.beta = ALL_PROVIDERS.iter().copied().filter(|p| p.verification() == Verification::Beta).collect();
            return self;
        }
        for name in setting.split(',').map(str::trim).filter(|n| !n.is_empty()) {
            match name.parse::<ProviderId>() {
                Ok(p) if !self.beta.contains(&p) => self.beta.push(p),
                Ok(_) => {}
                Err(e) => self.notes.push(format!("JEV_BETA_PROVIDERS: {e}; ignored")),
            }
        }
        self
    }

    /// Whether automatic routing may pick `provider`: verified ones always, beta ones only
    /// once opted in. Pins and `JEV_CHAINS` lists reach every provider regardless.
    pub fn auto_routes(&self, provider: ProviderId) -> bool {
        provider.verification() == Verification::Verified || self.beta.contains(&provider)
    }

    /// The override for `task`, if the user listed one.
    pub fn get(&self, task: TaskType) -> Option<&[&'static ModelSpec]> {
        self.chains.get(&task).map(Vec::as_slice)
    }
}

/// `"<provider>:<model id>"` to a catalog entry.
fn parse_model_ref(s: &str) -> Result<&'static ModelSpec, String> {
    let (provider, id) = s.split_once(':').ok_or_else(|| format!("`{s}` is not <provider>:<model id>"))?;
    let provider: ProviderId = provider.parse()?;
    find(provider, id.trim()).ok_or_else(|| format!("unknown model `{s}`"))
}
