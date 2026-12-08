//! The update check against a stub GitHub: it lists the Flashboard tags, then reads one release,
//! so the answer stays small however many jev-code releases the repository has.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::disallowed_types,
    clippy::disallowed_macros
)]

use jev_usage_io::http::HttpClient;
use jev_usage_io::updater::check_for_update;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const TAGS: &str = r#"[
    {"ref":"refs/tags/flashboard-v0.2.2"},
    {"ref":"refs/tags/flashboard-v0.4.0"},
    {"ref":"refs/tags/flashboard-v0.3.0"}
]"#;
const RELEASE_030: &str = r#"{"tag_name":"flashboard-v0.3.0","assets":[]}"#;

/// Serves `TAGS` and `RELEASE_030`; every other path (0.4.0's release among them) is a 404.
/// Returns the base URL and the paths asked for, in order.
async fn stub_github() -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let paths = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&paths);
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buf = vec![0_u8; 8192];
            let n = stream.read(&mut buf).await.unwrap();
            let head = String::from_utf8_lossy(&buf[..n]).into_owned();
            let path = head.split_whitespace().nth(1).unwrap_or("").to_owned();
            seen.lock().unwrap().push(path.clone());
            let (status, body) = match path.as_str() {
                "/repos/putraridho/jev-switch/git/matching-refs/tags/flashboard-v" => {
                    ("200 OK", TAGS)
                }
                "/repos/putraridho/jev-switch/releases/tags/flashboard-v0.3.0" => {
                    ("200 OK", RELEASE_030)
                }
                _ => ("404 Not Found", "{}"),
            };
            let reply = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(reply.as_bytes()).await.unwrap();
        }
    });
    (base, paths)
}

#[tokio::test]
async fn newest_tag_without_a_published_release_falls_back_to_the_one_before() {
    let (base, paths) = stub_github().await;
    let http = HttpClient::with_base(&base).unwrap();
    let release = check_for_update(&http, "0.2.2").await.unwrap();
    assert_eq!(release.tag, "flashboard-v0.3.0");
    assert!(release.available);
    assert_eq!(
        *paths.lock().unwrap(),
        [
            "/repos/putraridho/jev-switch/git/matching-refs/tags/flashboard-v",
            "/repos/putraridho/jev-switch/releases/tags/flashboard-v0.4.0",
            "/repos/putraridho/jev-switch/releases/tags/flashboard-v0.3.0",
        ]
    );
}
