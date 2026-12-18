//! Secrets lookup shared by every module that needs a key. An installed binary runs
//! from any directory without sourcing anything, so a key may live in the process
//! environment or in a `KEY=VALUE` file (`$KAEL_ENV` or `$JEV_ROUTER_ENV`, else `~/.kael.env`
//! when it exists, else `~/.jev-router.env`). Parsing is pure ([`parse_any`]) and separate from
//! the file IO.
//!
//! The product is being renamed from jev to Kael. Every `JEV_` setting also answers to its
//! `KAEL_` name ([`kael_twin`]), and the Kael name wins when both are set. `JEV_API_KEY` is the
//! exception: it is TypeSafe's Jev key, not a setting of this product, so it keeps its name.

use std::path::{Path, PathBuf};

/// The settings prefix before the rename.
const JEV_PREFIX: &str = "JEV_";
/// The settings prefix after the rename.
const KAEL_PREFIX: &str = "KAEL_";
/// The key file override, which is shorter under the new name.
const JEV_ENV_OVERRIDE: &str = "JEV_ROUTER_ENV";
const KAEL_ENV_OVERRIDE: &str = "KAEL_ENV";
/// TypeSafe's own key: it names the Jev models' provider, not this product, so no Kael twin.
const TYPESAFE_KEY: &str = "JEV_API_KEY";

/// The Kael name for a `JEV_` setting: `JEV_THEME` is `KAEL_THEME`, `JEV_ROUTER_ENV` is
/// `KAEL_ENV`. `None` for `JEV_API_KEY` and for names outside the `JEV_` family.
pub fn kael_twin(jev_name: &str) -> Option<String> {
    if jev_name == TYPESAFE_KEY {
        return None;
    }
    if jev_name == JEV_ENV_OVERRIDE {
        return Some(KAEL_ENV_OVERRIDE.to_string());
    }
    let rest = jev_name.strip_prefix(JEV_PREFIX).filter(|r| !r.is_empty())?;
    Some(format!("{KAEL_PREFIX}{rest}"))
}

/// The `JEV_` setting a `KAEL_` name stands for: the inverse of [`kael_twin`]. `None` for
/// `KAEL_API_KEY` (which would otherwise replace TypeSafe's key) and for other names.
pub fn jev_twin(kael_name: &str) -> Option<String> {
    if kael_name == KAEL_ENV_OVERRIDE {
        return Some(JEV_ENV_OVERRIDE.to_string());
    }
    let rest = kael_name.strip_prefix(KAEL_PREFIX).filter(|r| !r.is_empty())?;
    let jev = format!("{JEV_PREFIX}{rest}");
    (jev != TYPESAFE_KEY && jev != JEV_ENV_OVERRIDE).then_some(jev)
}

/// The `JEV_` settings to set from `vars` (a process environment): one `(JEV_name, value)` for
/// each non-empty `KAEL_` variable that has a [`jev_twin`]. Pure so it is testable without
/// touching the real environment.
pub fn kael_aliases(vars: impl IntoIterator<Item = (String, String)>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> =
        vars.into_iter().filter(|(_, v)| !v.is_empty()).filter_map(|(k, v)| jev_twin(&k).map(|jev| (jev, v))).collect();
    out.sort();
    out
}

/// Copy every `KAEL_` setting in the environment onto its `JEV_` name, so the code that reads
/// `JEV_` names honours the new names too. Call once at the start of a program, next to
/// [`super::platform::ensure_home`], before any thread reads the environment.
pub fn apply_kael_names() {
    for (name, value) in kael_aliases(std::env::vars()) {
        std::env::set_var(name, value);
    }
}

/// The first non-empty value for any of `names`, reading `text` as `KEY=VALUE`
/// lines. Accepts a leading `export `, trims whitespace and one layer of quotes,
/// and skips lines whose value is empty. File order decides between several names.
pub fn parse_any(text: &str, names: &[&str]) -> Option<String> {
    text.lines().find_map(|line| {
        let line = line.trim().trim_start_matches("export ").trim();
        let (key, value) = line.split_once('=')?;
        names
            .contains(&key.trim())
            .then(|| value.trim().trim_matches(|c| c == '"' || c == '\'').to_string())
            .filter(|v| !v.is_empty())
    })
}

/// [`parse_any`] for a single name.
pub fn parse(text: &str, name: &str) -> Option<String> {
    parse_any(text, &[name])
}

/// Where the key file lives: the override (`$KAEL_ENV` or `$JEV_ROUTER_ENV`) wins, else
/// `<home>/.kael.env` when that file exists, else `<home>/.jev-router.env`.
pub fn env_file_path(jev_router_env: Option<String>, home: Option<String>) -> Option<PathBuf> {
    env_file_path_with(jev_router_env, home, &|p| p.is_file())
}

/// [`env_file_path`] with the file check passed in, so the choice is testable without
/// touching the real file system.
pub fn env_file_path_with(
    override_path: Option<String>,
    home: Option<String>,
    exists: &dyn Fn(&Path) -> bool,
) -> Option<PathBuf> {
    if let Some(path) = override_path {
        return Some(PathBuf::from(path));
    }
    let home = home?;
    let kael = PathBuf::from(format!("{home}/.kael.env"));
    Some(if exists(&kael) { kael } else { PathBuf::from(format!("{home}/.jev-router.env")) })
}

/// The key file override from the environment: `$KAEL_ENV`, else `$JEV_ROUTER_ENV`.
fn env_file_override() -> Option<String> {
    from_env(KAEL_ENV_OVERRIDE).or_else(|| std::env::var(JEV_ENV_OVERRIDE).ok())
}

/// [`parse_any`] that also accepts the Kael name of each of `names`: a `KAEL_` line anywhere in
/// the file wins over the `JEV_` lines, so a file being moved to the new names can hold both.
pub fn parse_any_with_kael(text: &str, names: &[&str]) -> Option<String> {
    let kael: Vec<String> = names.iter().filter_map(|n| kael_twin(n)).collect();
    let kael: Vec<&str> = kael.iter().map(String::as_str).collect();
    (!kael.is_empty()).then(|| parse_any(text, &kael)).flatten().or_else(|| parse_any(text, names))
}

/// A non-empty environment variable. Empty counts as unset so a blank `export X=`
/// cannot shadow a real key in the file.
pub fn from_env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

/// The first value for any of `names` in the key file; `None` when the file is
/// missing or has none of them.
pub fn from_file_any(names: &[&str]) -> Option<String> {
    let path = env_file_path(env_file_override(), std::env::var("HOME").ok())?;
    parse_any_with_kael(&std::fs::read_to_string(path).ok()?, names)
}

/// `name` from the environment first, then from the key file.
pub fn lookup(name: &str) -> Option<String> {
    from_env(name).or_else(|| from_file_any(&[name]))
}

/// A number setting: `name` from the environment or the key file, parsed; `default` when
/// it is unset or not a number.
pub fn lookup_f64(name: &str, default: f64) -> f64 {
    parse_f64(lookup(name).as_deref(), default)
}

/// The pure half of [`lookup_f64`].
pub fn parse_f64(value: Option<&str>, default: f64) -> f64 {
    value.and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(default)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_settings_fall_back_to_the_default_when_unset_or_not_a_number() {
        assert_eq!(parse_f64(None, 0.85), 0.85);
        assert_eq!(parse_f64(Some(" 0.9 "), 0.85), 0.9);
        assert_eq!(parse_f64(Some("2"), 0.0), 2.0);
        for bad in ["", "abc", "NaN", "inf"] {
            assert_eq!(parse_f64(Some(bad), 7.0), 7.0, "{bad:?}");
        }
    }

    #[test]
    fn parses_plain_export_and_quoted_lines() {
        let text = "A=1\nexport B = \"two\"\n  C='three'  \n";
        assert_eq!(parse(text, "A").as_deref(), Some("1"));
        assert_eq!(parse(text, "B").as_deref(), Some("two"));
        assert_eq!(parse(text, "C").as_deref(), Some("three"));
    }

    #[test]
    fn missing_and_empty_values_are_none() {
        assert_eq!(parse("A=1\n", "B"), None);
        assert_eq!(parse("A=\nB=\"\"\n", "A"), None);
        assert_eq!(parse("A=\nB=\"\"\n", "B"), None);
        assert_eq!(parse("", "A"), None);
        assert_eq!(parse("no equals sign\n# A=1\n", "A"), None);
    }

    #[test]
    fn empty_line_is_skipped_and_search_continues() {
        assert_eq!(parse("A=\nA=2\n", "A").as_deref(), Some("2"));
    }

    #[test]
    fn name_must_match_exactly() {
        assert_eq!(parse("MY_A=1\nA_B=2\n", "A"), None);
    }

    #[test]
    fn value_keeps_inner_equals_signs() {
        assert_eq!(parse("A=x=y\n", "A").as_deref(), Some("x=y"));
    }

    #[test]
    fn any_of_several_names_takes_the_first_in_file_order() {
        let text = "JEV_API_KEY=second\nTYPESAFE_API_KEY=first\n";
        assert_eq!(parse_any(text, &["TYPESAFE_API_KEY", "JEV_API_KEY"]).as_deref(), Some("second"));
    }

    #[test]
    fn every_jev_setting_has_a_kael_name_except_typesafes_key() {
        assert_eq!(kael_twin("JEV_THEME").as_deref(), Some("KAEL_THEME"));
        assert_eq!(kael_twin("JEV_TRIAL").as_deref(), Some("KAEL_TRIAL"));
        assert_eq!(kael_twin("JEV_ROUTER_ENV").as_deref(), Some("KAEL_ENV"));
        assert_eq!(kael_twin("JEV_API_KEY"), None);
        assert_eq!(kael_twin("TYPESAFE_API_KEY"), None);
        assert_eq!(kael_twin("JEV_"), None);
    }

    #[test]
    fn kael_names_map_back_and_never_replace_typesafes_key() {
        assert_eq!(jev_twin("KAEL_THEME").as_deref(), Some("JEV_THEME"));
        assert_eq!(jev_twin("KAEL_ENV").as_deref(), Some("JEV_ROUTER_ENV"));
        assert_eq!(jev_twin("KAEL_API_KEY"), None);
        assert_eq!(jev_twin("KAEL_ROUTER_ENV"), None, "the override's Kael name is KAEL_ENV");
        assert_eq!(jev_twin("KAEL_"), None);
        assert_eq!(jev_twin("JEV_THEME"), None);
        assert_eq!(jev_twin("PATH"), None);
    }

    #[test]
    fn kael_twin_and_jev_twin_round_trip() {
        for jev in ["JEV_BELL", "JEV_PERMISSION_MODE", "JEV_ROUTER_ENV", "JEV_DELEGATE_BIN"] {
            assert_eq!(jev_twin(&kael_twin(jev).unwrap()).as_deref(), Some(jev));
        }
    }

    #[test]
    fn aliases_copy_non_empty_kael_settings_only() {
        let vars = [
            ("KAEL_THEME", "dark"),
            ("KAEL_BELL", ""),
            ("KAEL_API_KEY", "not-typesafe"),
            ("KAEL_ENV", "/x/e"),
            ("JEV_VIM", "1"),
            ("HOME", "/h"),
        ]
        .map(|(k, v)| (k.to_string(), v.to_string()));
        assert_eq!(
            kael_aliases(vars),
            vec![("JEV_ROUTER_ENV".to_string(), "/x/e".to_string()), ("JEV_THEME".to_string(), "dark".to_string())]
        );
    }

    #[test]
    fn key_file_kael_lines_win_over_jev_lines() {
        let text = "JEV_THEME=old\nKAEL_THEME=new\nJEV_BELL=1\n";
        assert_eq!(parse_any_with_kael(text, &["JEV_THEME"]).as_deref(), Some("new"));
        assert_eq!(parse_any_with_kael(text, &["JEV_BELL"]).as_deref(), Some("1"));
        assert_eq!(parse_any_with_kael("KAEL_API_KEY=x\nJEV_API_KEY=k\n", &["JEV_API_KEY"]).as_deref(), Some("k"));
        assert_eq!(parse_any_with_kael("KAEL_API_KEY=x\n", &["JEV_API_KEY"]), None);
        assert_eq!(parse_any_with_kael("TYPESAFE_API_KEY=t\n", &["TYPESAFE_API_KEY", "JEV_API_KEY"]).as_deref(), Some("t"));
    }

    #[test]
    fn key_file_prefers_kael_env_in_home_when_it_exists() {
        let none = |_: &Path| false;
        let kael_only = |p: &Path| p == Path::new("/h/.kael.env");
        assert_eq!(env_file_path_with(None, Some("/h".into()), &none), Some(PathBuf::from("/h/.jev-router.env")));
        assert_eq!(env_file_path_with(None, Some("/h".into()), &kael_only), Some(PathBuf::from("/h/.kael.env")));
        assert_eq!(env_file_path_with(Some("/x/e".into()), Some("/h".into()), &kael_only), Some(PathBuf::from("/x/e")));
        assert_eq!(env_file_path_with(None, None, &kael_only), None);
    }

    #[test]
    fn env_file_path_prefers_the_override_then_home() {
        assert_eq!(env_file_path(Some("/x/e".into()), Some("/h".into())), Some(PathBuf::from("/x/e")));
        assert_eq!(env_file_path(None, Some("/h".into())), Some(PathBuf::from("/h/.jev-router.env")));
        assert_eq!(env_file_path(None, None), None);
    }
}
