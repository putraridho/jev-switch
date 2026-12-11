//! Checks a mounted Flashboard .dmg against the window packager.json asks for.
//!
//!     cargo xtask check-dmg <mountpoint> <packager.json>
//!
//! Finder keeps the window's layout in the image's .DS_Store. When cargo-packager skips Finder (it
//! does when the CI variable is `true`; packaging/package.sh clears it) there is no .DS_Store, the
//! background is lost and Finder sorts the icons by name. This catches that before a release ships it.

mod ds_store;

use anyhow::{Context, Result};
use ds_store::DsStore;
use serde_json::Value;
use std::path::Path;

const USAGE: &str = "usage: cargo xtask check-dmg <mountpoint> <packager.json>";

/// Where packager.json places the app and the Applications link, in that order.
fn expected(conf: &Path) -> Result<Vec<(String, (i64, i64))>> {
    let config: Value = serde_json::from_str(&std::fs::read_to_string(conf).with_context(|| format!("reading {}", conf.display()))?)?;
    let dmg = &config["dmg"];
    let at = |place: &Value| -> Result<(i64, i64)> {
        let coordinate = |key: &str| place[key].as_f64().map(|n| n as i64).with_context(|| format!("dmg position without a number \"{key}\""));
        Ok((coordinate("x")?, coordinate("y")?))
    };
    let product = config["productName"].as_str().context("packager.json has no productName")?;
    Ok(vec![
        (format!("{product}.app"), at(&dmg["appPosition"])?),
        ("Applications".to_string(), at(&dmg["appFolderPosition"])?),
    ])
}

/// Everything wrong with the image at `mount`; empty when it is laid out as asked.
fn problems(mount: &Path, conf: &Path) -> Result<Vec<String>> {
    let mut found = Vec::new();
    let want = expected(conf)?;
    for (name, _) in &want {
        if !mount.join(name).exists() {
            found.push(format!("{name} is missing from the image"));
        }
    }
    let background = mount.join(".background");
    let has_background = background.is_dir() && std::fs::read_dir(&background).is_ok_and(|mut d| d.next().is_some());
    if !has_background {
        found.push("no .background image: the window would be blank".to_string());
    }
    let store = mount.join(".DS_Store");
    if !store.is_file() {
        found.push("no .DS_Store: Finder's layout was skipped, icons will sort by name".to_string());
        return Ok(found);
    }
    let parsed = DsStore::parse(&std::fs::read(&store)?).with_context(|| format!("reading {}", store.display()))?;
    for (name, (x, y)) in &want {
        match parsed.icon_place(name)? {
            None => found.push(format!("{name} has no position in .DS_Store")),
            Some((gx, gy)) if (i64::from(gx), i64::from(gy)) != (*x, *y) => {
                found.push(format!("{name} sits at ({gx}, {gy}), packager.json asks for ({x}, {y})"))
            }
            Some(_) => {}
        }
    }
    Ok(found)
}

pub fn main(args: &[String]) -> Result<i32> {
    let [mount, conf] = args else {
        eprintln!("{USAGE}");
        return Ok(1);
    };
    let found = problems(Path::new(mount), Path::new(conf))?;
    for line in &found {
        println!("::error title=.dmg layout::{line}");
    }
    if !found.is_empty() {
        return Ok(1);
    }
    println!("the .dmg window is laid out as packager.json asks");
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::ds_store::writer::{file, iloc, leaf};
    use super::*;
    use std::path::PathBuf;

    fn conf() -> PathBuf {
        crate::util::root().join("dashboard/native/packaging/packager.json")
    }

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("xtask-dmg-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn image(tag: &str) -> PathBuf {
        let mount = scratch(tag);
        std::fs::create_dir(mount.join("Flashboard.app")).unwrap();
        std::os::unix::fs::symlink("/", mount.join("Applications")).unwrap();
        mount
    }

    fn finish(mount: &Path, store: Option<Vec<u8>>) {
        std::fs::create_dir(mount.join(".background")).unwrap();
        std::fs::write(mount.join(".background/bg.tiff"), b"x").unwrap();
        if let Some(bytes) = store {
            std::fs::write(mount.join(".DS_Store"), bytes).unwrap();
        }
    }

    #[test]
    fn reads_the_places_from_the_real_config() {
        let want = expected(&conf()).unwrap();
        let raw: Value = serde_json::from_str(&std::fs::read_to_string(conf()).unwrap()).unwrap();
        let app = &raw["dmg"]["appPosition"];
        assert_eq!(want[0], ("Flashboard.app".to_string(), (app["x"].as_i64().unwrap(), app["y"].as_i64().unwrap())));
        assert_eq!(want[1].0, "Applications");
    }

    #[test]
    fn an_image_laid_out_without_finder_is_caught() {
        let mount = image("nofinder");
        let found = problems(&mount, &conf()).unwrap();
        assert!(found.iter().any(|p| p.contains(".background")), "{found:?}");
        assert!(found.iter().any(|p| p.contains(".DS_Store")), "{found:?}");
    }

    #[test]
    fn a_missing_app_is_named() {
        let found = problems(&scratch("empty"), &conf()).unwrap();
        assert!(found.iter().any(|p| p.starts_with("Flashboard.app is missing")), "{found:?}");
    }

    #[test]
    fn a_layout_as_asked_passes_and_a_moved_icon_is_named() {
        let want = expected(&conf()).unwrap();
        let place = |app: (u32, u32)| {
            file(&[leaf(&[iloc("Applications", want[1].1 .0 as u32, want[1].1 .1 as u32), iloc("Flashboard.app", app.0, app.1)])])
        };
        let good = image("good");
        finish(&good, Some(place((want[0].1 .0 as u32, want[0].1 .1 as u32))));
        assert_eq!(problems(&good, &conf()).unwrap(), Vec::<String>::new());
        let moved = image("moved");
        finish(&moved, Some(place((1, 2))));
        let found = problems(&moved, &conf()).unwrap();
        assert_eq!(found, [format!("Flashboard.app sits at (1, 2), packager.json asks for ({}, {})", want[0].1 .0, want[0].1 .1)]);
    }

    #[test]
    fn an_icon_without_a_place_is_named() {
        let mount = image("noplace");
        finish(&mount, Some(file(&[leaf(&[iloc("Applications", 1, 1)])])));
        let found = problems(&mount, &conf()).unwrap();
        assert!(found.iter().any(|p| p == "Flashboard.app has no position in .DS_Store"), "{found:?}");
    }

    #[test]
    fn wrong_arguments_exit_one() {
        assert_eq!(main(&[]).unwrap(), 1);
    }
}
