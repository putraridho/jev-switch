//! The folder the Workspace pages apply to (Chat's folder; the one Flashboard runs in), as
//! the user reads it: under the home folder it starts with `~`.

/// `path` as shown: `/home/ridho/src/jev-switch` with home `/home/ridho` reads
/// `~/src/jev-switch`; a path outside home stays as it is.
pub fn tilde(path: &str, home: Option<&str>) -> String {
    let path = path.trim_end_matches('/');
    let Some(home) = home.map(|h| h.trim_end_matches('/')).filter(|h| !h.is_empty()) else {
        return path.to_owned();
    };
    match path.strip_prefix(home) {
        Some("") => "~".to_owned(),
        Some(rest) if rest.starts_with('/') => format!("~{rest}"),
        _ => path.to_owned(),
    }
}

/// The link beside the folder that picks another one.
pub const CHANGE: &str = "Change";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_reads_as_a_tilde() {
        assert_eq!(tilde("/home/ridho/src/jev-switch", Some("/home/ridho")), "~/src/jev-switch");
        assert_eq!(tilde("/home/ridho/", Some("/home/ridho/")), "~");
        assert_eq!(tilde("/home/ridhosomething/x", Some("/home/ridho")), "/home/ridhosomething/x");
        assert_eq!(tilde("/srv/app", Some("/home/ridho")), "/srv/app");
        assert_eq!(tilde("/srv/app", None), "/srv/app");
        assert_eq!(tilde("/srv/app", Some("")), "/srv/app");
    }
}
