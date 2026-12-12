//! The phone server over a real socket: the page, pairing, the state and an answer, with the
//! agents monitor played by the test.

use std::sync::Arc;

use remote::application::access::fakes::{Counting, MemoryStore, Still};
use remote::application::access::Access;
use remote::domain::answer::{Outcome, PhoneReply};
use remote::domain::view::PhoneView;
use remote::infrastructure::desk::channel;
use remote::infrastructure::server::{bind, serve, Ctx};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use flashboard_agents::domain::agent::{Agent, AgentId, AgentState, Approval, Ask, Origin};

fn waiting_agent() -> Agent {
    Agent {
        id: AgentId(7),
        title: "Release latest main".into(),
        provider: "Codex".into(),
        model: "gpt-5.5".into(),
        repo: "lunagraph".into(),
        origin: Origin::Terminal,
        here: false,
        state: AgentState::WaitingForYou(Ask::Approval(Approval {
            command: "rm -rf ~/.local/opt/lunagraph".into(),
            short: "rm -rf …".into(),
            destructive: Some("rm -rf ~/.local/opt/lunagraph".into()),
            explanation: "Deletes 1 file outside the workspace.".into(),
            policy: "Auto mode · outside the workspace".into(),
            can_always: true,
            verb: flashboard_agents::domain::agent::Verb::Run,
        })),
        elapsed_secs: 300,
        waiting_secs: 240,
        step_count: 9,
        recent: Vec::new(),
        summary: String::new(),
        turn: Vec::new(),
    }
}

/// Sends one request and reads the whole response (status line, headers, body).
async fn send(addr: std::net::SocketAddr, request: String) -> (u16, String, String) {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut out = String::new();
    stream.read_to_string(&mut out).await.unwrap();
    let (head, body) = out.split_once("\r\n\r\n").unwrap_or((&out, ""));
    let status = head.split(' ').nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    (status, head.to_owned(), body.to_owned())
}

fn get(host: &str, path: &str, token: Option<&str>) -> String {
    let auth = token.map(|t| format!("Cookie: flashboard={t}\r\n")).unwrap_or_default();
    format!("GET {path} HTTP/1.1\r\nHost: {host}\r\n{auth}Connection: close\r\n\r\n")
}

fn post(host: &str, path: &str, token: Option<&str>, body: &str) -> String {
    let auth = token.map(|t| format!("Cookie: flashboard={t}\r\n")).unwrap_or_default();
    format!(
        "POST {path} HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{host}\r\nContent-Type: application/json\r\nUser-Agent: Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) Safari/604.1\r\n{auth}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

#[tokio::test]
async fn a_phone_pairs_reads_what_waits_and_answers_it() {
    let listeners = bind(&["127.0.0.1:0".parse().unwrap()]).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let host = addr.to_string();
    let (desk, mut feed) = channel();
    let access = Arc::new(Access::new(Box::new(MemoryStore::default()), Box::new(Counting::default()), Box::new(Still::default())));
    let serving = serve(&tokio::runtime::Handle::current(), listeners, Ctx { access: Arc::clone(&access), desk: Arc::new(desk), host_name: "desk".into(), hosts: vec![host.clone()] });

    let (status, head, body) = send(addr, get(&host, "/pair", None)).await;
    assert_eq!(status, 200);
    assert!(body.contains("/app.js"));
    assert!(head.contains("content-security-policy: default-src 'none'"), "{head}");
    assert_eq!(send(addr, get("evil.example:7311", "/", None)).await.0, 403);

    let code = access.offer().unwrap().code;
    let (status, head, body) = send(addr, post(&host, "/api/pair", None, &format!(r#"{{"code":"{code}"}}"#))).await;
    assert_eq!(status, 200, "{body}");
    // The token comes only in an HttpOnly, SameSite=Strict cookie, never in the body.
    assert_eq!(body, r#"{"paired":true}"#);
    let cookie = head.lines().find_map(|line| line.strip_prefix("set-cookie: ")).expect("a cookie");
    assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Strict"), "{cookie}");
    let token = cookie.strip_prefix("flashboard=").and_then(|rest| rest.split(';').next()).unwrap().to_owned();
    assert_eq!(access.phones()[0].name, "iPhone · Safari");

    let view = PhoneView::of(&[&waiting_agent()]);
    let key = view.waiting[0].key.0.clone();
    feed.publish(view);
    let (status, _, body) = send(addr, get(&host, "/api/state", Some(&token))).await;
    assert_eq!(status, 200);
    // A phone paired before the cookie still gets in with its Bearer token, and is given the cookie.
    let bearer = format!("GET /api/state HTTP/1.1\r\nHost: {host}\r\nAuthorization: Bearer {token}\r\nConnection: close\r\n\r\n");
    let (status, head, _) = send(addr, bearer).await;
    assert_eq!(status, 200);
    assert!(head.contains(&format!("set-cookie: flashboard={token};")), "{head}");
    assert!(body.contains(r#""title":"Release latest main""#), "{body}");
    assert!(body.contains(r#""kind":"approval""#));

    let monitor = tokio::spawn(async move {
        let asked = feed.answers.recv().await.unwrap();
        asked.reply.send(Outcome::Sent).unwrap();
        asked.answer
    });
    let answer = format!(r#"{{"agent":7,"key":"{key}","reply":{{"kind":"deny","note":"move it to /tmp"}}}}"#);
    let (_, _, body) = send(addr, post(&host, "/api/answer", Some(&token), &answer)).await;
    assert_eq!(body, r#"{"outcome":"sent"}"#);
    assert_eq!(monitor.await.unwrap().reply, PhoneReply::Deny { note: "move it to /tmp".into() });
    assert!(access.phones()[0].answered_ms.is_some());

    drop(serving);
    tokio::task::yield_now().await;
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    assert!(TcpStream::connect(addr).await.is_err(), "it stops listening once dropped");
}

#[tokio::test(start_paused = true)]
async fn a_body_that_never_finishes_is_cut_off() {
    let listeners = bind(&["127.0.0.1:0".parse().unwrap()]).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let host = addr.to_string();
    let (desk, _feed) = channel();
    let access = Arc::new(Access::new(Box::new(MemoryStore::default()), Box::new(Counting::default()), Box::new(Still::default())));
    let _serving = serve(&tokio::runtime::Handle::current(), listeners, Ctx { access, desk: Arc::new(desk), host_name: "desk".into(), hosts: vec![host.clone()] });
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let head = format!("POST /api/pair HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{host}\r\nContent-Type: application/json\r\nContent-Length: 100\r\n\r\n{{\"code\":");
    stream.write_all(head.as_bytes()).await.unwrap();
    let mut out = vec![0_u8; 512];
    let read = stream.read(&mut out).await.unwrap();
    let response = String::from_utf8_lossy(&out[..read]);
    assert!(response.starts_with("HTTP/1.1 408"), "{response}");
}
