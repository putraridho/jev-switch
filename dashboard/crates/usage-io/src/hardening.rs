//! Process hardening at start (DESIGN 8.8, 8.4): umask 022, `RLIMIT_CORE` 0,
//! `PR_SET_DUMPABLE` 0 and the panic hook (base name and line only). T15 writes the body.

/// Applies the hardening. Called first, before any thread or child exists.
pub fn apply() {
    #[cfg(unix)]
    {
        use rustix::fs::Mode;
        use rustix::process::{setrlimit, umask, Resource, Rlimit};

        // umask 022, not 077: the chat's coding agents inherit it, and the files they create in
        // the user's project must get normal permissions. The app's own files never rely on the
        // umask (they are created 0600 / 0700 explicitly, DESIGN 8.4).
        let _ = umask(Mode::from_bits_truncate(0o022));
        // No core dumps.
        let _ = setrlimit(
            Resource::Core,
            Rlimit {
                current: Some(0),
                maximum: Some(0),
            },
        );
    }
    // The process is not dumpable by other users.
    #[cfg(target_os = "linux")]
    {
        use rustix::process::{set_dumpable_behavior, DumpableBehavior};
        let _ = set_dumpable_behavior(DumpableBehavior::NotDumpable);
    }
    // The panic hook prints a base name and a line number, never a path or the payload.
    std::panic::set_hook(Box::new(|info| {
        use std::io::Write;
        let msg = format!("panicked at {}\n", panic_place(info));
        let _ = std::io::stderr().write_all(msg.as_bytes());
    }));
}

/// Where a panic happened, as `<file base name>:<line>`: never a path or the payload.
pub fn panic_place(info: &std::panic::PanicHookInfo<'_>) -> String {
    let (file, line) = info
        .location()
        .map_or(("<unknown>", 0), |l| (l.file(), l.line()));
    format!("{}:{line}", base_name(file))
}

/// A source path's last component, with either separator.
fn base_name(file: &str) -> &str {
    file.rsplit(['/', '\\']).next().unwrap_or(file)
}

#[cfg(test)]
mod tests {
    use super::base_name;

    #[test]
    fn a_place_names_only_the_file() {
        assert_eq!(base_name("/home/me/src/app/main.rs"), "main.rs");
        assert_eq!(base_name("C:\\src\\app\\main.rs"), "main.rs");
        assert_eq!(base_name("main.rs"), "main.rs");
    }
}
