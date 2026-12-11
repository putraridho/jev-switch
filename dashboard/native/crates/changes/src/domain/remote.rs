//! Where a pull request for a branch is opened.

/// The compare page on the remote's host for `branch` against `base`, when `remote` is a
/// GitHub address (`git@github.com:owner/repo.git`, `https://github.com/owner/repo`, `ssh://git@...`).
pub fn compare_url(remote: &str, base: &str, branch: &str) -> Option<String> {
    let remote = remote.trim();
    // A token or user in the address ("https://user:token@github.com/...") is not part of the page.
    let remote = match remote.split_once("://") {
        Some((scheme, rest)) if rest.split('/').next().is_some_and(|host| host.contains('@')) && scheme.starts_with("http") => {
            return compare_url(&format!("{scheme}://{}", rest.split_once('@').map_or(rest, |(_, host)| host)), base, branch);
        }
        _ => remote,
    };
    let rest = remote
        .strip_prefix("git@github.com:")
        .or_else(|| remote.strip_prefix("ssh://git@github.com/"))
        .or_else(|| remote.strip_prefix("https://github.com/"))
        .or_else(|| remote.strip_prefix("http://github.com/"))?;
    let repo = rest.trim_end_matches('/').trim_end_matches(".git");
    let (owner, name) = repo.split_once('/')?;
    if owner.is_empty() || name.is_empty() || name.contains('/') {
        return None;
    }
    Some(format!("https://github.com/{owner}/{name}/compare/{}...{}?expand=1", encode(base), encode(branch)))
}

/// `url`, a compare page from [`compare_url`], with the pull request's description filled in.
pub fn with_body(url: &str, body: &str) -> String {
    let join = if url.contains('?') { '&' } else { '?' };
    format!("{url}{join}body={}", encode(body))
}

/// Percent-encodes what a URL path can't hold, leaving `/` (branch names have them).
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => out.push(char::from(byte)),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_compare_page_takes_a_description() {
        let url = "https://github.com/acme/app/compare/main...jev/x?expand=1";
        assert_eq!(with_body(url, "Goes with: api."), format!("{url}&body=Goes%20with%3A%20api."));
    }

    #[test]
    fn github_remotes_give_a_compare_page() {
        let want = Some("https://github.com/acme/app/compare/main...claude/fix-escape?expand=1".to_owned());
        assert_eq!(compare_url("git@github.com:acme/app.git", "main", "claude/fix-escape"), want);
        assert_eq!(compare_url("https://github.com/acme/app.git\n", "main", "claude/fix-escape"), want);
        assert_eq!(compare_url("https://github.com/acme/app", "main", "claude/fix-escape"), want);
        assert_eq!(compare_url("ssh://git@github.com/acme/app.git", "main", "claude/fix-escape"), want);
        assert_eq!(compare_url("https://user:token@github.com/acme/app.git", "main", "claude/fix-escape"), want);
    }

    #[test]
    fn other_hosts_and_odd_names_give_nothing() {
        assert_eq!(compare_url("git@gitlab.com:acme/app.git", "main", "b"), None);
        assert_eq!(compare_url("https://github.com/acme", "main", "b"), None);
        assert_eq!(compare_url("/srv/git/app.git", "main", "b"), None);
    }

    #[test]
    fn a_branch_name_is_encoded() {
        let url = compare_url("git@github.com:a/b.git", "main", "fix #1 now").unwrap_or_default();
        assert!(url.ends_with("main...fix%20%231%20now?expand=1"), "{url}");
    }
}
