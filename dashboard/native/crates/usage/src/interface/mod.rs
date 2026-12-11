//! The GPUI views, drawn from the Waffle design (`Flashboard · Dashboard`, Usage frames).

pub mod backdrop;
pub mod chart;
pub mod detail;
pub mod first_run;
pub mod meter;
pub mod page;
pub mod parts;
pub mod status;

/// The page's keys. GPUI's `actions!` expands to code that names `serde_json::Value`, which
/// the dashboard's clippy settings disallow for app code, and its structs carry no docs; the
/// names say what each key does.
#[allow(clippy::disallowed_types, missing_docs)]
pub mod keys {
    use gpui::{actions, App, KeyBinding};

    actions!(usage, [Back]);

    /// The key context of a provider's page.
    pub const DETAIL: &str = "UsageDetail";

    /// Escape leaves a provider's page.
    pub fn bind(cx: &mut App) {
        cx.bind_keys([KeyBinding::new("escape", Back, Some(DETAIL))]);
    }
}
