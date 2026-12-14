//! DDD architecture rules for the `turnout` workspace:
//! 1. Every crate in `turnout/crates/*` exposes `domain`, `application`, `infrastructure`, and `interface`.
//! 2. `domain` never imports `application`, `infrastructure`, `interface`, `gpui`, `serde`, `std::fs`, `std::env` or `std::process`.
//! 3. `application` never imports `infrastructure`, `interface` or `gpui`.

use std::fs;
use std::path::{Path, PathBuf};

const CRATES: &[&str] = &["kit", "sessions", "conversation", "details", "settings", "app"];

fn crates_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .to_path_buf()
}

fn rust_files_under(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(rust_files_under(&path));
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
    out
}

#[test]
fn every_turnout_crate_has_all_four_ddd_layers() {
    let root = crates_root();
    for name in CRATES {
        let src = root.join(name).join("src");
        for layer in ["domain", "application", "infrastructure", "interface"] {
            let mod_dir = src.join(layer).join("mod.rs");
            let flat_rs = src.join(format!("{layer}.rs"));
            assert!(
                mod_dir.is_file() || flat_rs.is_file(),
                "crate `{name}` is missing layer `{layer}`"
            );
        }
    }
}

#[test]
fn domain_layer_stays_pure_of_outer_layers_gpui_and_io() {
    let root = crates_root();
    let banned = [
        "crate::application",
        "crate::infrastructure",
        "crate::interface",
        "use gpui",
        "gpui::",
        "serde::",
        "std::fs",
        "std::env",
        "std::process",
    ];
    for name in CRATES {
        for file in rust_files_under(&root.join(name).join("src").join("domain")) {
            let text = fs::read_to_string(&file).expect("readable domain source");
            for needle in banned {
                assert!(
                    !text.contains(needle),
                    "domain purity violation in {}: found `{needle}`",
                    file.display()
                );
            }
        }
    }
}

#[test]
fn application_layer_never_imports_infrastructure_interface_or_gpui() {
    let root = crates_root();
    let banned = ["crate::infrastructure", "crate::interface", "use gpui", "gpui::"];
    for name in CRATES {
        for file in rust_files_under(&root.join(name).join("src").join("application")) {
            let text = fs::read_to_string(&file).expect("readable application source");
            for needle in banned {
                assert!(
                    !text.contains(needle),
                    "layer rule violation in {}: found `{needle}`",
                    file.display()
                );
            }
        }
    }
}
