//! Opening a web link from a chat reply in the person's browser. The webview never follows a
//! link itself (that would replace the app); it asks for this instead. Only `http` and
//! `https` addresses are opened, and the address goes to the system's opener as one
//! argument, never through a shell.

use std::process::{Command, Stdio};

/// The longest address opened.
const URL_MAX: usize = 4_096;

/// The address to open, or why it is refused: one line, no spaces or control characters,
/// starting with `http://` or `https://`.
pub fn web_address(url: &str) -> Result<&str, String> {
    let url = url.trim();
    if url.is_empty() || url.len() > URL_MAX {
        return Err("That link is empty or too long.".to_owned());
    }
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("That link has spaces or control characters in it.".to_owned());
    }
    let lower = url.to_ascii_lowercase();
    let host_start = if lower.starts_with("https://") {
        8
    } else if lower.starts_with("http://") {
        7
    } else {
        return Err("Only web links (http or https) open in the browser.".to_owned());
    };
    if url.len() == host_start {
        return Err("That link has no address after its scheme.".to_owned());
    }
    Ok(url)
}

/// The system's opener for an address: `open` on macOS, the URL handler on Windows,
/// `xdg-open` elsewhere.
fn opener(url: &str) -> Command {
    let mut command = if cfg!(target_os = "macos") {
        Command::new("open")
    } else if cfg!(windows) {
        let mut c = Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler");
        c
    } else {
        Command::new("xdg-open")
    };
    command.arg(url);
    command
}

/// Starts the person's browser on `url` (checked by [`web_address`]) and returns at once;
/// a background thread reaps the opener when it exits.
pub fn open(url: &str) -> Result<(), String> {
    let url = web_address(url)?;
    let mut child = opener(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Could not start the browser: {e}"))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_links_pass_trimmed() {
        assert_eq!(web_address(" https://example.com/a?b=1&c=2 "), Ok("https://example.com/a?b=1&c=2"));
        assert_eq!(web_address("HTTP://example.com"), Ok("HTTP://example.com"));
    }

    #[test]
    fn other_schemes_and_odd_text_are_refused() {
        for bad in [
            "",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "example.com",
            "https://",
            "https://a b",
            "https://a\nb",
            "-https://a",
        ] {
            assert!(web_address(bad).is_err(), "{bad:?} should be refused");
        }
        assert!(web_address(&format!("https://{}", "a".repeat(URL_MAX))).is_err());
    }

    #[test]
    fn the_opener_gets_the_address_as_one_argument() {
        let command = opener("https://example.com/?q=a&b");
        let args: Vec<_> = command.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(args.last().map(String::as_str), Some("https://example.com/?q=a&b"));
    }
}
