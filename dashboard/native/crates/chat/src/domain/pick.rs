//! The model pin: which provider or exact model the next turns run on, or Auto, where the
//! router chooses. The picker's rows are built here, with the words each one says; the
//! adapter hands in the catalog and the pin it keeps (`chat.json`, shared with the Tauri app).

use super::room::ProviderRoom;
use super::transcript::Text;

/// The chip's value when the router chooses.
pub use super::composer::AUTO;

/// The first row's help.
pub const AUTO_HELP: &str = "Router picks per turn";
/// The sheet's caption over the rows.
pub const CAPTION: &str = "Model";
/// The link on a row that cannot take a turn.
pub const SET_UP: &str = "Set up";

/// What the next turns are pinned to.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum Pin {
    /// The router picks per turn.
    #[default]
    Auto,
    /// Only this provider's models ("Claude").
    Provider(Text),
    /// One exact model.
    Model {
        /// The provider that owns it ("Claude").
        provider: Text,
        /// The catalog's id.
        id: Text,
    },
}

impl Pin {
    /// The chip's value: "Auto", "Claude", "Claude · claude-opus-5-5".
    pub fn label(&self) -> String {
        match self {
            Self::Auto => AUTO.to_owned(),
            Self::Provider(provider) => provider.to_string(),
            Self::Model { provider, id } => format!("{provider} · {id}"),
        }
    }

    /// The provider it narrows to, if any.
    pub fn provider(&self) -> Option<&str> {
        match self {
            Self::Auto => None,
            Self::Provider(provider) | Self::Model { provider, .. } => Some(provider),
        }
    }
}

/// A provider as the picker lists it: whether its CLI can run a turn now, and its models.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CatalogProvider {
    /// "Claude".
    pub name: Text,
    /// It can run turns (signed in or keyed, installed).
    pub ready: bool,
    /// Why it cannot, or its status line, in the service's words ("no API key").
    pub detail: Text,
    /// Its plan, when known ("Max 5x").
    pub plan: Option<Text>,
    /// The ids of its models, in the catalog's order.
    pub models: Vec<Text>,
}

/// The providers and the pin in force.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Catalog {
    /// The pin now.
    pub pin: Pin,
    /// Every provider, in the picker's order.
    pub providers: Vec<CatalogProvider>,
}

/// What a row picks.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// Auto, or a provider: a name over its help line.
    Choice,
    /// An exact model, under its provider: one line in the mono face.
    Model,
}

/// One row of the picker.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Row {
    /// What choosing it pins.
    pub pin: Pin,
    /// The row's kind.
    pub kind: Kind,
    /// Its name ("Auto", "Claude", "claude-opus-5-5").
    pub title: Text,
    /// The line under it ("Max 5x · 5-hour · 2h 10m", "Not ready · no API key").
    pub help: Text,
    /// It can be chosen.
    pub ready: bool,
    /// It is the pin now.
    pub selected: bool,
}

impl Catalog {
    /// The picker's rows: Auto, then each provider followed by its models when it is ready.
    /// `rooms` supplies each provider's usage line; without one a provider says its plan or
    /// "Ready".
    pub fn rows(&self, rooms: &[ProviderRoom]) -> Vec<Row> {
        let mut rows = vec![Row {
            pin: Pin::Auto,
            kind: Kind::Choice,
            title: AUTO.into(),
            help: AUTO_HELP.into(),
            ready: true,
            selected: self.pin == Pin::Auto,
        }];
        for provider in &self.providers {
            let help: Text = if provider.ready {
                match rooms.iter().find(|room| room.name == provider.name) {
                    Some(room) if room.used.is_some() => room.line.clone(),
                    _ => provider.plan.clone().unwrap_or_else(|| "Ready".into()),
                }
            } else {
                format!("Not ready · {}", provider.detail).into()
            };
            let pin = Pin::Provider(provider.name.clone());
            rows.push(Row { selected: self.pin == pin, pin, kind: Kind::Choice, title: provider.name.clone(), help, ready: provider.ready });
            if provider.ready {
                for id in &provider.models {
                    let pin = Pin::Model { provider: provider.name.clone(), id: id.clone() };
                    rows.push(Row { selected: self.pin == pin, pin, kind: Kind::Model, title: id.clone(), help: "".into(), ready: true });
                }
            }
        }
        rows
    }
}

/// Where an arrow key, Home or End moves among the rows that can be chosen, from `at` (the
/// highlighted row, if any); `None` for any other key or when nothing can be chosen.
pub fn step(rows: &[Row], at: Option<usize>, key: &str) -> Option<usize> {
    let enabled: Vec<usize> = rows.iter().enumerate().filter(|(_, row)| row.ready).map(|(i, _)| i).collect();
    let here = at.and_then(|at| enabled.iter().position(|&i| i == at));
    let next = match (key, here) {
        ("home", _) => 0,
        ("end", _) => enabled.len().checked_sub(1)?,
        ("down", Some(i)) => (i + 1).min(enabled.len().saturating_sub(1)),
        ("down", None) => 0,
        ("up", Some(i)) => i.saturating_sub(1),
        ("up", None) => enabled.len().checked_sub(1)?,
        _ => return None,
    };
    enabled.get(next).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn provider(name: &str, ready: bool, models: &[&str]) -> CatalogProvider {
        CatalogProvider { name: name.into(), ready, detail: "no API key".into(), plan: None, models: models.iter().map(|m| (*m).into()).collect() }
    }

    fn catalog(pin: Pin) -> Catalog {
        Catalog { pin, providers: vec![provider("Claude", true, &["opus", "sonnet"]), provider("DeepSeek", false, &["chat"])] }
    }

    #[test]
    fn the_chip_says_what_is_pinned() {
        assert_eq!(Pin::Auto.label(), "Auto");
        assert_eq!(Pin::Provider("Claude".into()).label(), "Claude");
        assert_eq!(Pin::Model { provider: "Claude".into(), id: "opus".into() }.label(), "Claude · opus");
        assert_eq!(Pin::Model { provider: "Claude".into(), id: "opus".into() }.provider(), Some("Claude"));
        assert_eq!(Pin::Auto.provider(), None);
    }

    #[test]
    fn rows_are_auto_then_each_provider_with_its_models_when_ready() {
        let rooms = [ProviderRoom { name: "Claude".into(), line: "Max 5x · 5-hour · 2h".into(), used: Some(64) }];
        let rows = catalog(Pin::Provider("Claude".into())).rows(&rooms);
        let shown: Vec<(&str, &str, bool, bool)> = rows.iter().map(|r| (&*r.title, &*r.help, r.ready, r.selected)).collect();
        assert_eq!(
            shown,
            [
                ("Auto", "Router picks per turn", true, false),
                ("Claude", "Max 5x · 5-hour · 2h", true, true),
                ("opus", "", true, false),
                ("sonnet", "", true, false),
                ("DeepSeek", "Not ready · no API key", false, false),
            ]
        );
        assert_eq!(rows[2].kind, Kind::Model);
    }

    #[test]
    fn a_ready_provider_without_a_reading_says_its_plan_or_ready() {
        let mut with_plan = catalog(Pin::Auto);
        with_plan.providers[0].plan = Some("Max 5x".into());
        assert_eq!(&*with_plan.rows(&[])[1].help, "Max 5x");
        assert_eq!(&*catalog(Pin::Auto).rows(&[])[1].help, "Ready");
        assert!(catalog(Pin::Auto).rows(&[])[0].selected);
    }

    #[test]
    fn a_pinned_model_is_the_selected_row() {
        let rows = catalog(Pin::Model { provider: "Claude".into(), id: "sonnet".into() }).rows(&[]);
        assert_eq!(rows.iter().filter(|r| r.selected).map(|r| &*r.title).collect::<Vec<_>>(), ["sonnet"]);
    }

    #[test]
    fn arrows_skip_rows_that_cannot_be_chosen() {
        let rows = catalog(Pin::Auto).rows(&[]);
        // Auto, Claude, opus, sonnet, DeepSeek (not ready).
        assert_eq!(step(&rows, None, "down"), Some(0));
        assert_eq!(step(&rows, Some(0), "down"), Some(1));
        assert_eq!(step(&rows, Some(3), "down"), Some(3));
        assert_eq!(step(&rows, Some(0), "up"), Some(0));
        assert_eq!(step(&rows, None, "up"), Some(3));
        assert_eq!(step(&rows, Some(2), "home"), Some(0));
        assert_eq!(step(&rows, Some(0), "end"), Some(3));
        assert_eq!(step(&rows, Some(0), "x"), None);
    }
}
