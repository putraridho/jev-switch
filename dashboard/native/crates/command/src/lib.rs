//! Flashboard's keyboard model (Settings › Keyboard, the command palette, the cheatsheet).
//!
//! One keymap owns every default binding: `domain::catalog` lists each command with its keys
//! per context, `domain::keymap` merges the person's changes (`keymap.json`, read by
//! `infrastructure::file`) and answers "what is bound to what" for the hints in buttons, the
//! palette, the cheatsheet and the remapping page. The keys are written once in GPUI's own
//! shape (`secondary-k`: ⌘ on macOS, Ctrl elsewhere) and drawn per platform.
//!
//! Layers follow `docs/architecture/DDD.md`: `domain` is pure (strokes, the catalog, the
//! reserved keys of each OS, clashes), `application` holds the palette's search and the
//! ports, `infrastructure` the file, `interface` the GPUI views and the live keymap.

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod interface;

pub use domain::catalog::{self, Def, Group};
pub use domain::keymap::{Binding, Keymap};
pub use domain::platform::Platform;
pub use domain::stroke::Stroke;
pub use interface::live::{change, file, hint, hints, init, keymap, open_file, pause, problems, reset_all, set_singles, singles};
