//! Which addresses Flashboard opens in the person's browser. A link in a chat reply or a
//! question comes from a model or a tool, so only `http` and `https` addresses open, and only
//! when they are one line without spaces or control characters. Whoever opens the address (the
//! window system's opener) gets it as one argument, never through a shell.

/// The longest address opened.
const URL_MAX: usize = 4_096;

/// The address to open, or why it is refused (one sentence for the person).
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

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::disallowed_types,
    clippy::disallowed_macros
)]
mod tests {
    use super::*;

    #[test]
    fn web_links_pass_trimmed() {
        assert_eq!(web_address(" https://example.com/a?b=1&c=2 "), Ok("https://example.com/a?b=1&c=2"));
        assert_eq!(web_address("HTTP://example.com"), Ok("HTTP://example.com"));
    }

    #[test]
    fn other_schemes_and_odd_text_are_refused() {
        for bad in ["", "file:///etc/passwd", "javascript:alert(1)", "example.com", "https://", "https://a b", "https://a\nb", "-https://a"] {
            assert!(web_address(bad).is_err(), "{bad:?} should be refused");
        }
        assert!(web_address(&format!("https://{}", "a".repeat(URL_MAX))).is_err());
    }
}
