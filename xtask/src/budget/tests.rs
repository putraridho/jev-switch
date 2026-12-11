//! Unit tests on small synthetic Rust sources.

use super::analyse;

const SRC: &str = "// fn commented() {
fn real() {
    let s = \"} fn fake() {\";
    let c = '}';
    let r = r#\"}}}\"#;
    /* } */
}

fn lifetimes<'a>(x: &'a str) -> &'a str {
    x
}

trait T {
    fn declared(&self);
}

#[cfg(test)]
mod tests {
    fn helper() {
        let _ = 1;
    }
    #[test]
    fn t() {}
}
";

fn names(fns: &[(String, usize, usize)]) -> Vec<&str> {
    fns.iter().map(|f| f.0.as_str()).collect()
}

#[test]
fn strings_comments_and_chars_do_not_confuse_brace_matching() {
    let (_, fns) = analyse(SRC);
    let seen: Vec<(&str, usize)> = fns.iter().map(|f| (f.0.as_str(), f.2)).collect();
    assert_eq!(seen, [("real", 6), ("lifetimes", 3)]);
}

#[test]
fn the_cfg_test_module_is_not_production() {
    let (lines, fns) = analyse(SRC);
    assert_eq!(lines, 16);
    assert!(!names(&fns).contains(&"helper"));
}

#[test]
fn a_cfg_test_item_without_a_body_is_skipped() {
    assert_eq!(analyse("#[cfg(test)]\nuse x::y;\nfn a() {\n}\n").0, 2);
}

#[test]
fn a_cfg_test_function_is_skipped() {
    let (lines, fns) = analyse("fn a() {}\n#[cfg(test)]\n#[allow(x)]\nfn b() {\n}\n");
    assert_eq!((lines, names(&fns)), (1, vec!["a"]));
}

fn run_main(extra: &[&str]) -> i32 {
    let dir = std::env::temp_dir().join(format!("budget-test-{}-{}", std::process::id(), extra.join("_")));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("big.rs"), format!("fn long() {{\n{}}}\n", "    let _ = 1;\n".repeat(10))).unwrap();
    std::fs::write(dir.join("small.rs"), "fn ok() {}\n").unwrap();
    let mut args: Vec<String> = ["--root", dir.to_str().unwrap(), "--max-file", "5", "--max-fn", "5"].map(String::from).to_vec();
    args.extend(extra.iter().map(|s| s.to_string()));
    let code = super::main(&args).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    code
}

#[test]
fn report_mode_exits_zero() {
    assert_eq!(run_main(&[]), 0);
}

#[test]
fn fail_exits_one_with_offenders() {
    assert_eq!(run_main(&["--fail"]), 1);
}

#[test]
fn max_offenders_is_the_ratchet() {
    assert_eq!(run_main(&["--max-offenders", "2"]), 0);
    assert_eq!(run_main(&["--max-offenders", "1"]), 1);
}

#[test]
fn walk_skips_test_only_files_and_globs_match() {
    let dir = std::env::temp_dir().join(format!("budget-walk-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("a/src/tests")).unwrap();
    std::fs::write(dir.join("a/src/x.rs"), "").unwrap();
    std::fs::write(dir.join("a/src/x_tests.rs"), "").unwrap();
    std::fs::write(dir.join("a/src/tests/y.rs"), "").unwrap();
    let files = super::walk::rust_files(&dir.join("a/src"));
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(files.len(), 1);
    assert!(files[0].1.ends_with("a/src/x.rs"));
}
