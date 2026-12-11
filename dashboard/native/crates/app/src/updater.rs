//! `flashboard --check-update` and `flashboard --update` (also `flashboard update`): the same
//! check and install as Settings › About, run from a terminal. They print one line and exit
//! without starting the app.

use jev_usage_io::http::HttpClient;
use jev_usage_io::updater::{check_for_update, install_update, Placement, ReleaseAsset};

/// What to tell the person, and how the process ends.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Report {
    /// The line, with its newline.
    pub text: String,
    /// Whether it goes to stderr (a failure) rather than stdout.
    pub failed: bool,
}

impl Report {
    fn said(text: String) -> Self {
        Self { text, failed: false }
    }

    fn failed(text: &str) -> Self {
        Self { text: format!("Flashboard: {text}\n"), failed: true }
    }
}

fn version(v: jev_usage_core::update::Semver) -> String {
    format!("{}.{}.{}", v.major, v.minor, v.patch)
}

/// The line for a check that found nothing newer.
pub fn up_to_date(current: &str) -> Report {
    Report::said(format!("Flashboard {current} is up to date.\n"))
}

/// The line for a check that found `latest` (and, without `install`, how to take it).
pub fn available(latest: &str, current: &str) -> Report {
    Report::said(format!("Flashboard {latest} is available (installed: {current}). Run `flashboard --update` to update.\n"))
}

/// The line when an install ended: where the installer was saved when the person runs it, or
/// that a restart uses the new copy when the running one was replaced.
pub fn installed(latest: &str, placement: Option<Placement>) -> Report {
    Report::said(match placement {
        Some(Placement::Saved(path)) => format!("Downloaded verified Flashboard {latest} installer to {}\n", path.display()),
        _ => format!("Updated Flashboard to {latest}. Restart Flashboard to use it.\n"),
    })
}

async fn run(install: bool) -> Vec<Report> {
    let Ok(http) = HttpClient::new() else { return vec![Report::failed("could not initialize HTTP client")] };
    let current = env!("CARGO_PKG_VERSION");
    let Ok(release) = check_for_update(&http, current).await else {
        return vec![Report::failed("could not check GitHub for releases")];
    };
    let latest = version(release.latest);
    if !release.available {
        return vec![up_to_date(current)];
    }
    if !install {
        return vec![available(&latest, current)];
    }
    let start = Report::said(format!("Updating Flashboard {current} -> {latest}...\n"));
    vec![start, finish(&http, &release, &latest).await]
}

async fn finish(http: &HttpClient, release: &ReleaseAsset, latest: &str) -> Report {
    match install_update(http, release).await {
        Ok((done, placement)) if done.updated => installed(latest, placement),
        Ok(_) => Report::said(String::new()),
        Err(_) => Report::failed("update failed (download or checksum verification failed)"),
    }
}

/// Runs the check (or the install) and exits the process with the code it earned.
pub fn run_and_exit(install: bool) -> ! {
    use std::io::Write;
    let reports = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(runtime) => runtime.block_on(run(install)),
        Err(_) => vec![Report::failed("could not start update runtime")],
    };
    let mut code = 0;
    for report in reports {
        let written = if report.failed {
            code = 1;
            std::io::stderr().write_all(report.text.as_bytes())
        } else {
            std::io::stdout().write_all(report.text.as_bytes())
        };
        drop(written);
    }
    std::process::exit(code);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn the_lines_are_the_ones_the_old_app_printed() {
        assert_eq!(up_to_date("1.0.0").text, "Flashboard 1.0.0 is up to date.\n");
        assert_eq!(available("1.1.0", "1.0.0").text, "Flashboard 1.1.0 is available (installed: 1.0.0). Run `flashboard --update` to update.\n");
        assert_eq!(installed("1.1.0", None).text, "Updated Flashboard to 1.1.0. Restart Flashboard to use it.\n");
        assert_eq!(installed("1.1.0", Some(Placement::Saved(PathBuf::from("/tmp/x.dmg")))).text, "Downloaded verified Flashboard 1.1.0 installer to /tmp/x.dmg\n");
        assert_eq!(installed("1.1.0", Some(Placement::Replaced(PathBuf::from("/Applications/Flashboard.app")))).text, "Updated Flashboard to 1.1.0. Restart Flashboard to use it.\n");
        assert!(Report::failed("could not check GitHub for releases").failed);
    }
}
