//! Turnout's design system crate: pure tokens and icon geometry (`domain`), shared appearance
//! state (`application`), bundled Waffle fonts and SVG marks (`infrastructure`), and GPUI
//! building blocks (`interface`).

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod interface;

pub use domain::icons::IconName;
pub use domain::tokens::{ButtonVariant, ProviderMark, Spacing, Status, TextSize, ThemeMode, Tokens};
pub use infrastructure::assets::TurnoutAssets;
pub use interface::theme::{Palette, MONO, SANS, SERIF};
