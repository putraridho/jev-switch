use super::*;

/// Times 100k stdout lines (~20 MB) through the runner's reader, best of 5.
/// `cargo test --release -p jev-backend process::child::tests::perf -- --ignored --nocapture`
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore]
async fn reading_a_large_stdout() {
    let dir = scratch_dir("perf");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("out.txt");
    let mut body = String::with_capacity(21 << 20);
    let pad = "x".repeat(195);
    for i in 0..100_000 {
        body.push_str(&format!("TEXT:{i:06}{pad}\n"));
    }
    std::fs::write(&file, &body).unwrap();
    let script: &'static str = Box::leak(format!("cat '{}'; echo FIN:done", file.display()).into_boxed_str());
    let mut best = Duration::MAX;
    for _ in 0..5 {
        let mut n = 0usize;
        let start = std::time::Instant::now();
        let r = run_turn(&fake_cli(script), &req(), Duration::from_secs(30), &mut |_| n += 1).await;
        best = best.min(start.elapsed());
        assert_eq!(r.unwrap().text, "done");
        assert_eq!(n, 100_000);
    }
    println!("100k lines, {} bytes: best {best:?}", body.len());
    let _ = std::fs::remove_dir_all(&dir);
}
