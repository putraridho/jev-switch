//! `/uninstall` and `jev-code uninstall`: remove the programs an installer wrote and the
//! jev-orchestrate mod, and nothing else.
//!
//! The files are the six programs beside the running `jev-code` and the mod under the data
//! folder; they are the same names the installers use ([`release_update::PROGRAMS`]). Settings,
//! the API key, sessions and the audit log stay, because removing them is not what "uninstall
//! the program" means and someone may install it again. A copy a native package installed
//! belongs to the package manager, so it is never deleted here: the plan names the command that
//! removes it instead.

use std::path::{Path, PathBuf};

use crate::app::release_update;

/// The link to `jev-code` under the product's new name, which scripts/install.sh makes beside
/// it. Only a link is ours: a real file called `kael` belongs to something else.
const KAEL_LINK: &str = "kael";

/// What `/uninstall` would remove.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// The folder the programs are in.
    pub dir: PathBuf,
    /// The programs and stale `.<name>.new` / `.<name>.old` files that exist.
    pub files: Vec<PathBuf>,
    /// The jev-orchestrate mod folder, when it exists.
    pub mods: Option<PathBuf>,
    /// The native package (`deb`, `rpm`, `pkg`, `msi`) that owns this copy, if one does.
    pub package: Option<String>,
}

/// What an uninstall removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// The files removed.
    pub removed: Vec<PathBuf>,
    /// Whether the mod folder was removed.
    pub mods_removed: bool,
    /// On Windows, the running `jev-code.exe`, which can only be removed after it exits.
    pub running_left: Option<PathBuf>,
}

/// The command that removes a copy a native package installed.
pub fn package_command(kind: &str) -> String {
    match kind {
        "deb" => "sudo apt-get remove jev-code".into(),
        "rpm" => "sudo dnf remove jev-code (or yum / zypper remove jev-code)".into(),
        "pkg" => "sudo rm -f /usr/local/bin/jev-{code,ask,delegate-mcp,chat,gateway,claude} && sudo pkgutil --forget dev.jev.code".into(),
        "msi" => "Settings > Apps > jev-code > Uninstall".into(),
        other => format!("your package manager (the .{other} package)"),
    }
}

/// Look at the running install and decide what `/uninstall` would remove.
pub fn plan() -> Result<Plan, String> {
    let dir = release_update::install_dir()?;
    plan_at(&dir, release_update::package_kind(&dir), release_update::mods_dir())
}

/// [`plan`] for a folder, its package kind and the data folder: pure over the files that exist,
/// so a test can use a scratch folder.
pub fn plan_at(dir: &Path, package: Option<String>, mods_dir: Option<PathBuf>) -> Result<Plan, String> {
    if let Some(kind) = package {
        return Ok(Plan { dir: dir.to_path_buf(), files: Vec::new(), mods: None, package: Some(kind) });
    }
    let platform = release_update::Platform::detect()
        .ok_or_else(|| format!("there is no jev-code build for {}-{}", std::env::consts::OS, std::env::consts::ARCH))?;
    let mut files = Vec::new();
    for name in platform.files() {
        for candidate in [name.clone(), format!(".{name}.new"), format!(".{name}.old")] {
            let path = dir.join(candidate);
            if std::fs::symlink_metadata(&path).is_ok() {
                files.push(path);
            }
        }
    }
    let kael = dir.join(KAEL_LINK);
    if std::fs::symlink_metadata(&kael).is_ok_and(|m| m.file_type().is_symlink()) {
        files.push(kael);
    }
    let mods = mods_dir.map(|d| d.join("jev-orchestrate")).filter(|p| std::fs::symlink_metadata(p).is_ok());
    if files.is_empty() && mods.is_none() {
        return Err(format!(
            "no installed jev-code programs were found in {}; run /uninstall from the installed jev-code, or run scripts/install.sh --uninstall",
            dir.display()
        ));
    }
    Ok(Plan { dir: dir.to_path_buf(), files, mods, package: None })
}

/// Remove what `plan` listed. The running program is left on Windows (its file is locked) and
/// named in [`Outcome::running_left`].
pub fn apply(plan: &Plan) -> Result<Outcome, String> {
    if let Some(kind) = &plan.package {
        return Err(format!("this jev-code came from the .{kind} package; remove it with: {}", package_command(kind)));
    }
    let running = std::env::current_exe().ok();
    let mut outcome = Outcome { removed: Vec::new(), mods_removed: false, running_left: None };
    let mut errors = Vec::new();
    for file in &plan.files {
        if cfg!(windows) && running.as_deref().is_some_and(|exe| same_file(exe, file)) {
            outcome.running_left = Some(file.clone());
            continue;
        }
        match std::fs::remove_file(file) {
            Ok(()) => outcome.removed.push(file.clone()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => errors.push(format!("could not remove {}: {e}", file.display())),
        }
    }
    if let Some(mods) = &plan.mods {
        match std::fs::remove_dir_all(mods) {
            Ok(()) => outcome.mods_removed = true,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => errors.push(format!("could not remove {}: {e}", mods.display())),
        }
    }
    if errors.is_empty() { Ok(outcome) } else { Err(errors.join("; ")) }
}

/// Whether two paths name the same file, resolving links.
fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("jev-uninstall-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn it_lists_the_programs_and_stale_files_and_leaves_a_package_to_its_manager() {
        let dir = scratch("plan");
        let names = release_update::Platform::detect().unwrap().files();
        for name in &names {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        std::fs::write(dir.join(format!(".{}.new", names[0])), b"x").unwrap();
        let mods = dir.join("mods");
        std::fs::create_dir_all(mods.join("jev-orchestrate")).unwrap();
        let plan = plan_at(&dir, None, Some(mods.clone())).unwrap();
        assert_eq!(plan.files.len(), names.len() + 1);
        assert_eq!(plan.mods, Some(mods.join("jev-orchestrate")));
        assert!(plan.package.is_none());

        let owned = plan_at(&dir, Some("deb".into()), Some(mods)).unwrap();
        assert_eq!(owned.package.as_deref(), Some("deb"));
        assert!(owned.files.is_empty() && owned.mods.is_none());
        assert!(apply(&owned).unwrap_err().contains("apt-get remove"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn applying_removes_only_the_planned_files_and_the_mod() {
        let dir = scratch("apply");
        let names = release_update::Platform::detect().unwrap().files();
        for name in &names {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        std::fs::write(dir.join("keep.txt"), b"x").unwrap();
        let mods = dir.join("mods");
        std::fs::create_dir_all(mods.join("jev-orchestrate")).unwrap();
        let plan = plan_at(&dir, None, Some(mods.clone())).unwrap();
        let outcome = apply(&plan).unwrap();
        assert_eq!(outcome.removed.len(), names.len());
        assert!(!dir.join(&names[0]).exists());
        assert!(dir.join("keep.txt").exists(), "an unrelated file is kept");
        assert!(!mods.join("jev-orchestrate").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn the_kael_link_is_removed_but_a_real_kael_file_is_not() {
        let dir = scratch("kael");
        let names = release_update::Platform::detect().unwrap().files();
        for name in &names {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        std::os::unix::fs::symlink("jev-code", dir.join("kael")).unwrap();
        let plan = plan_at(&dir, None, None).unwrap();
        assert!(plan.files.contains(&dir.join("kael")), "the link install.sh made is ours");
        apply(&plan).unwrap();
        assert!(std::fs::symlink_metadata(dir.join("kael")).is_err());

        for name in &names {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        std::fs::write(dir.join("kael"), b"someone else's program").unwrap();
        let plan = plan_at(&dir, None, None).unwrap();
        assert!(!plan.files.contains(&dir.join("kael")), "a real file named kael is not ours");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_folder_with_no_programs_is_refused() {
        let dir = scratch("empty");
        assert!(plan_at(&dir, None, None).unwrap_err().contains("no installed jev-code"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn package_commands_name_each_package_manager() {
        assert!(package_command("deb").contains("apt-get"));
        assert!(package_command("rpm").contains("dnf"));
        assert!(package_command("pkg").contains("pkgutil"));
        assert!(package_command("msi").contains("Apps"));
    }
}
