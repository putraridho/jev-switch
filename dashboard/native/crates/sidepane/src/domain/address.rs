//! Where the page may go by itself: any local address is free, another site waits for you.

/// Whether an address is on this machine.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Reach {
    /// localhost, 127.0.0.0/8, ::1, 0.0.0.0 or a `.localhost` name: Claude opens it by itself.
    Local,
    /// Anywhere else: Claude asks first, with the approval card.
    Outside,
}

/// An address as typed into the bar, made whole: `localhost:5173` is `http://localhost:5173/`.
pub fn normalise(typed: &str) -> String {
    let typed = typed.trim();
    let with_scheme = if typed.contains("://") || typed.starts_with("about:") { typed.to_owned() } else { format!("http://{typed}") };
    match with_scheme.split_once("://") {
        Some((scheme, rest)) if !rest.contains('/') => format!("{scheme}://{rest}/"),
        _ => with_scheme,
    }
}

/// The host of an address, lower-cased, without its port or brackets.
pub fn host(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let authority = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
    let host = if let Some(inner) = authority.strip_prefix('[') { inner.split(']').next().unwrap_or_default() } else { authority.split(':').next().unwrap_or_default() };
    host.to_ascii_lowercase()
}

/// Whether the page may open `url` without asking.
pub fn reach(url: &str) -> Reach {
    let host = host(url);
    let parts: Vec<&str> = host.split('.').collect();
    let loopback = parts.len() == 4 && parts[0] == "127" && parts.iter().all(|part| part.parse::<u8>().is_ok());
    let local = loopback || host == "localhost" || host.ends_with(".localhost") || host == "::1" || host == "0.0.0.0";
    if local || url.starts_with("about:") {
        Reach::Local
    } else {
        Reach::Outside
    }
}

/// The address as the bar shows it: no scheme, no trailing slash on a bare host.
pub fn shown(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.strip_suffix('/').filter(|bare| !bare.contains('/')).unwrap_or(rest).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_addresses_are_free_and_others_ask() {
        for url in ["http://localhost:5173/settings", "http://127.0.0.1:8080", "http://[::1]:3000/", "http://app.localhost/", "http://0.0.0.0:4000", "about:blank"] {
            assert_eq!(reach(url), Reach::Local, "{url}");
        }
        for url in ["https://example.com", "http://localhost.example.com", "http://127.0.0.1.nip.io", "http://user@evil.com", "http://128.0.0.1"] {
            assert_eq!(reach(url), Reach::Outside, "{url}");
        }
    }

    #[test]
    fn typed_addresses_are_made_whole_and_shown_short() {
        assert_eq!(normalise("localhost:5173"), "http://localhost:5173/");
        assert_eq!(normalise(" https://x.dev/a "), "https://x.dev/a");
        assert_eq!(shown("http://localhost:5173/"), "localhost:5173");
        assert_eq!(shown("http://localhost:5173/settings"), "localhost:5173/settings");
        assert_eq!(host("http://user@Example.COM:80/x"), "example.com");
    }
}
