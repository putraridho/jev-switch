//! The XDG autostart entry: the one file written outside the state directory (DESIGN 9.13).

use std::path::Path;

/// Why the autostart entry could not be made to match the setting.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum AutostartError {
    /// The binary's path is not valid UTF-8 or not an existing file; nothing was written.
    InvalidExec,
    /// The entry could not be written or removed.
    Write,
}

const FILE_NAME: &str = "dev.jev.flashboard.desktop";

/// The entry's text: `Name=Flashboard`, `Exec=<quoted exec> --hidden`. Pure.
pub fn desktop_entry(exec: &str) -> String {
    let mut quoted = String::with_capacity(exec.len().saturating_add(2));
    quoted.push('"');
    for c in exec.chars() {
        match c {
            '"' | '`' | '$' => {
                quoted.push('\\');
                quoted.push(c);
            }
            // The spec unescapes the string first, then the quoted argument: a literal
            // backslash is written as four.
            '\\' => quoted.push_str("\\\\\\\\"),
            '%' => quoted.push_str("%%"),
            _ => quoted.push(c),
        }
    }
    quoted.push('"');
    format!(
        "[Desktop Entry]\nType=Application\nName=Flashboard\nExec={quoted} --hidden\nX-GNOME-Autostart-enabled=true\n"
    )
}

/// Makes `<config_home>/autostart/dev.jev.flashboard.desktop` match `enabled` (atomic, 0600;
/// rewrites when `Exec` differs).
pub fn reconcile(enabled: bool, exec: &Path, config_home: &Path) -> Result<(), AutostartError> {
    let dir = config_home.join("autostart");
    let path = dir.join(FILE_NAME);
    if !enabled {
        return match jev_usage_io::fsutil::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(_) => Err(AutostartError::Write),
        };
    }
    let exec_str = exec.to_str().ok_or(AutostartError::InvalidExec)?;
    // A line break in the path would start a new line of the entry.
    if exec_str.contains(['\n', '\r']) {
        return Err(AutostartError::InvalidExec);
    }
    if !exec.is_file() {
        return Err(AutostartError::InvalidExec);
    }
    let text = desktop_entry(exec_str);
    // The autostart folder is shared with other apps: create it when missing, but never
    // change the mode of one that is there.
    if !dir.is_dir() && jev_usage_io::fsutil::ensure_private_dir(&dir).is_err() {
        return Err(AutostartError::Write);
    }
    match jev_usage_io::fsutil::write_private_atomic(&path, text.as_bytes()) {
        Ok(()) => Ok(()),
        Err(_) => Err(AutostartError::Write),
    }
}

/// The macOS LaunchAgent plist text for `exec` started with `--hidden`. Pure.
#[cfg(target_os = "macos")]
fn launch_agent_plist(exec: &str) -> String {
    let escaped = exec
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n\
         <dict>\n\
           <key>Label</key>\n\
           <string>dev.jev.flashboard</string>\n\
           <key>ProgramArguments</key>\n\
           <array>\n\
             <string>{escaped}</string>\n\
             <string>--hidden</string>\n\
           </array>\n\
           <key>RunAtLoad</key>\n\
           <true/>\n\
         </dict>\n\
         </plist>\n"
    )
}

/// The user's config home: `XDG_CONFIG_HOME`, else `~/.config`.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn config_home() -> Option<std::path::PathBuf> {
    match std::env::var_os("XDG_CONFIG_HOME") {
        Some(dir) if !dir.is_empty() => Some(std::path::PathBuf::from(dir)),
        _ => std::env::var_os("HOME")
            .filter(|home| !home.is_empty())
            .map(|home| std::path::PathBuf::from(home).join(".config")),
    }
}

#[cfg(target_os = "macos")]
fn apply_platform(enabled: bool, exec: &Path) -> Result<(), AutostartError> {
    let home = std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(std::path::PathBuf::from)
        .ok_or(AutostartError::InvalidExec)?;
    let dir = home.join("Library").join("LaunchAgents");
    let path = dir.join("dev.jev.flashboard.plist");
    if !enabled {
        return jev_usage_io::fsutil::remove_file(&path).map_err(|_| AutostartError::Write);
    }
    let exec_str = exec.to_str().ok_or(AutostartError::InvalidExec)?;
    if exec_str.contains(['\n', '\r']) || !exec.is_file() {
        return Err(AutostartError::InvalidExec);
    }
    if !dir.is_dir() && jev_usage_io::fsutil::ensure_private_dir(&dir).is_err() {
        return Err(AutostartError::Write);
    }
    let text = launch_agent_plist(exec_str);
    jev_usage_io::fsutil::write_private_atomic(&path, text.as_bytes())
        .map_err(|_| AutostartError::Write)
}

#[cfg(target_os = "windows")]
fn apply_platform(enabled: bool, exec: &Path) -> Result<(), AutostartError> {
    let appdata = std::env::var_os("APPDATA")
        .filter(|d| !d.is_empty())
        .map(std::path::PathBuf::from)
        .ok_or(AutostartError::InvalidExec)?;
    let dir = appdata
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
        .join("Startup");
    let path = dir.join("Flashboard.cmd");
    if !enabled {
        return jev_usage_io::fsutil::remove_file(&path).map_err(|_| AutostartError::Write);
    }
    let exec_str = exec.to_str().ok_or(AutostartError::InvalidExec)?;
    if exec_str.contains(['\n', '\r', '"']) || !exec.is_file() {
        return Err(AutostartError::InvalidExec);
    }
    if !dir.is_dir() && jev_usage_io::fsutil::ensure_private_dir(&dir).is_err() {
        return Err(AutostartError::Write);
    }
    let text = format!("@echo off\r\nstart \"\" \"{exec_str}\" --hidden\r\n");
    jev_usage_io::fsutil::write_private_atomic(&path, text.as_bytes())
        .map_err(|_| AutostartError::Write)
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn apply_platform(enabled: bool, exec: &Path) -> Result<(), AutostartError> {
    let config = config_home().ok_or(AutostartError::InvalidExec)?;
    reconcile(enabled, exec, &config)
}

/// Makes the autostart entry match `enabled` for the running binary and reports a failure on
/// the diagnostic channel (the app keeps running either way).
pub fn apply(enabled: bool) {
    let result = match std::env::current_exe() {
        Ok(exec) => apply_platform(enabled, &exec),
        Err(_) => Err(AutostartError::InvalidExec),
    };
    if result.is_err() {
        jev_usage_io::diag::emit(jev_usage_io::diag::DiagEvent::AutostartFailed);
    }
}
