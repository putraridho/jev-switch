//! The phone page's HTTP/1.1 server. It listens only on the addresses it is given, answers
//! only requests addressed to one of them by name (`Host`), takes writes only as same-origin
//! JSON `POST`s, and wants a paired phone's token for everything but the page itself and
//! pairing. The token lives in an `HttpOnly`, `SameSite=Strict` cookie set when the phone
//! pairs, so no script on the page can read it; a phone paired before the cookie still sends
//! it as `Authorization: Bearer …` once, and is handed the cookie in return. Its accept loops
//! sleep until a connection comes and stop when the [`Serving`] handle is dropped.
//!
//! [`handle`] is the whole of its behaviour, over plain request and response values; the rest
//! of this file moves bytes between those values and hyper.

use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use http_body_util::{BodyExt, Full, Limited};
use hyper::body::{Bytes, Incoming as Body};
use hyper::header::{self, HeaderValue};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::{TokioIo, TokioTimer};
use serde::Serialize;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::task::JoinSet;

use super::wire;
use crate::application::access::{Access, Denied, PairRefused};
use crate::application::ports::Desk;
use crate::domain::answer::{resolve, Outcome, PhoneAnswer};

/// The cookie that carries a paired phone's token.
const COOKIE: &str = "flashboard";
/// How long the phone's browser keeps the cookie: 400 days, the most browsers allow. Removing
/// the phone in Settings ends it at once whatever the cookie says.
const COOKIE_DAYS: u32 = 400;

/// The longest a request for the state is held open waiting for a change.
pub const LONG_POLL: Duration = Duration::from_secs(25);
/// The largest request body taken.
const BODY_MAX: usize = 16 * 1024;
/// Connections served at once on one address; more are closed at once.
const CONNECTIONS_MAX: usize = 32;
/// How long a connection may take to send its request head.
const HEAD_TIMEOUT: Duration = Duration::from_secs(10);
/// How long a request may take to send its body.
const BODY_TIMEOUT: Duration = Duration::from_secs(10);
/// The longest any request may take, whole, but the state's long poll.
const DEADLINE: Duration = Duration::from_secs(15);

const INDEX: &str = include_str!("page/index.html");
const SCRIPT: &str = include_str!("page/app.js");
const STYLE: &str = include_str!("page/app.css");

/// What the server needs: who may use it, the agents, and the names it answers to.
pub struct Ctx {
    /// The pairing offer and the paired phones.
    pub access: Arc<Access>,
    /// The agents monitor.
    pub desk: Arc<dyn Desk>,
    /// This computer's name, for the page's header.
    pub host_name: String,
    /// The `Host` values it answers to: each address it listens on, with the port.
    pub hosts: Vec<String>,
}

/// A request's method, as far as the server cares.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Method {
    /// `GET`.
    Get,
    /// `POST`.
    Post,
    /// Anything else.
    Other,
}

/// A request, as [`handle`] reads it.
#[derive(Clone, Debug, Default)]
pub struct Request {
    /// The method.
    pub method: Option<Method>,
    /// The path, without the query.
    pub path: String,
    /// The query, without the `?`.
    pub query: String,
    /// The `Host` header.
    pub host: Option<String>,
    /// The `Origin` header.
    pub origin: Option<String>,
    /// The token from the cookie, else from `Authorization: Bearer …` (a phone paired before
    /// the cookie).
    pub token: Option<String>,
    /// The token came as a Bearer header, not in the cookie: the answer moves it to the cookie.
    pub bearer: bool,
    /// The body is declared as JSON.
    pub json: bool,
    /// The `User-Agent` header.
    pub user_agent: String,
    /// The body.
    pub body: Vec<u8>,
}

/// A response, as [`handle`] writes it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Response {
    /// The status code.
    pub status: u16,
    /// The content type.
    pub kind: &'static str,
    /// The body.
    pub body: Vec<u8>,
    /// What to put in the phone's cookie: a token to keep, or `Some("")` to drop it.
    pub cookie: Option<String>,
}

impl Response {
    fn json(status: u16, value: &impl Serialize) -> Self {
        Self { status, kind: "application/json", body: serde_json::to_vec(value).unwrap_or_default(), cookie: None }
    }

    /// This response, setting the phone's cookie to `token` (empty: dropping it).
    fn keeping(self, token: impl Into<String>) -> Self {
        Self { cookie: Some(token.into()), ..self }
    }

    fn failed(status: u16, error: &'static str) -> Self {
        Self::json(status, &wire::Failed { error })
    }

    fn text(kind: &'static str, body: &str) -> Self {
        Self::bytes(kind, body.as_bytes())
    }

    fn bytes(kind: &'static str, body: &[u8]) -> Self {
        Self { status: 200, kind, body: body.to_vec(), cookie: None }
    }
}

/// Answers `request`.
pub async fn handle(ctx: &Ctx, request: Request) -> Response {
    let Some(host) = request.host.as_deref().filter(|host| ctx.hosts.iter().any(|known| known == host)) else {
        return Response::failed(403, "forbidden");
    };
    let method = request.method.unwrap_or(Method::Other);
    if method == Method::Post && (request.origin.as_deref() != Some(&format!("http://{host}")) || !request.json) {
        return Response::failed(403, "forbidden");
    }
    match (method, request.path.as_str()) {
        (Method::Get, "/" | "/pair") => Response::text("text/html; charset=utf-8", INDEX),
        (Method::Get, "/app.js") => Response::text("text/javascript; charset=utf-8", SCRIPT),
        (Method::Get, "/app.css") => Response::text("text/css; charset=utf-8", STYLE),
        (Method::Get, "/fonts/sans.ttf") => Response::bytes("font/ttf", waffle::fonts::SANS),
        (Method::Get, "/fonts/sans-medium.ttf") => Response::bytes("font/ttf", waffle::fonts::SANS_MEDIUM),
        (Method::Get, "/fonts/mono.ttf") => Response::bytes("font/ttf", waffle::fonts::MONO),
        (Method::Get, "/fonts/serif.ttf") => Response::bytes("font/ttf", waffle::fonts::SERIF),
        (Method::Post, "/api/pair") => pair(ctx, &request),
        (Method::Get, "/api/state") => state(ctx, &request).await,
        (Method::Post, "/api/answer") => answer(ctx, &request).await,
        (Method::Get | Method::Post, _) => Response::failed(404, "not_found"),
        (Method::Other, _) => Response::failed(405, "method"),
    }
}

fn pair(ctx: &Ctx, request: &Request) -> Response {
    let Some(offer) = serde_json::from_slice::<wire::Pair>(&request.body).ok().and_then(wire::Pair::offer) else {
        return Response::failed(400, "bad_request");
    };
    match ctx.access.pair(&offer, &request.user_agent) {
        Ok(token) => Response::json(200, &wire::Paired { paired: true }).keeping(token),
        Err(PairRefused::Throttled) => Response::failed(429, "throttled"),
        Err(PairRefused::Wrong) => Response::failed(403, "wrong"),
        Err(PairRefused::Over) => Response::failed(403, "over"),
        Err(PairRefused::Broken) => Response::failed(500, "broken"),
    }
}

fn refused(denied: Denied) -> Response {
    match denied {
        Denied::Throttled => Response::failed(429, "throttled"),
        // A removed phone's cookie is of no more use: the browser drops it.
        Denied::Unknown => Response::failed(401, "removed").keeping(""),
    }
}

/// `response` to a phone that sent its token as a Bearer header: the token moves to the cookie.
fn moved_to_cookie(request: &Request, response: Response) -> Response {
    match (&request.token, request.bearer, response.status) {
        (Some(token), true, 200) => response.keeping(token.clone()),
        _ => response,
    }
}

/// The `Set-Cookie` value that keeps `token` (or drops the cookie when it is empty): only for
/// this server's own requests (`SameSite=Strict`), out of reach of the page's script
/// (`HttpOnly`). It can't be `Secure`: the page is served over plain HTTP on the tailnet or
/// the local network.
fn set_cookie(token: &str) -> String {
    let age = if token.is_empty() { 0 } else { COOKIE_DAYS * 24 * 60 * 60 };
    format!("{COOKIE}={token}; Path=/; Max-Age={age}; HttpOnly; SameSite=Strict")
}

/// The phone's token in a `Cookie` header, if it has one.
fn cookie_token(header: &str) -> Option<String> {
    header.split(';').find_map(|pair| pair.trim().strip_prefix(COOKIE)?.strip_prefix('=')).filter(|token| !token.is_empty()).map(str::to_owned)
}

fn since(query: &str) -> Option<u64> {
    query.split('&').find_map(|pair| pair.strip_prefix("since=")).and_then(|n| n.parse().ok())
}

async fn state(ctx: &Ctx, request: &Request) -> Response {
    let token = request.token.as_deref().unwrap_or_default();
    if let Err(denied) = ctx.access.phone(token) {
        return refused(denied);
    }
    if let Some(seen) = since(&request.query).filter(|seen| *seen == ctx.desk.look().0) {
        let _ = tokio::time::timeout(LONG_POLL, ctx.desk.changed(seen)).await;
        if let Err(denied) = ctx.access.phone(token) {
            return refused(denied);
        }
    }
    let (generation, view) = ctx.desk.look();
    moved_to_cookie(request, Response::json(200, &wire::State::of(&ctx.host_name, generation, &view)))
}

async fn answer(ctx: &Ctx, request: &Request) -> Response {
    let phone = match ctx.access.phone(request.token.as_deref().unwrap_or_default()) {
        Ok(phone) => phone,
        Err(denied) => return refused(denied),
    };
    let Ok(answer) = serde_json::from_slice::<wire::Answer>(&request.body).map(PhoneAnswer::from) else {
        return Response::failed(400, "bad_request");
    };
    let outcome = match resolve(&ctx.desk.look().1, &answer) {
        Ok(_) => ctx.desk.answer(answer).await,
        Err(outcome) => outcome,
    };
    if outcome == Outcome::Sent {
        ctx.access.answered(phone);
    }
    Response::json(200, &wire::Answered::from(outcome))
}

/// The server, running; dropping it stops listening and closes every connection.
pub struct Serving {
    /// The addresses it listens on.
    pub addresses: Vec<SocketAddr>,
    _stop: watch::Sender<()>,
}

/// Listens on each of `addresses` (none of them unspecified).
pub async fn bind(addresses: &[SocketAddr]) -> std::io::Result<Vec<TcpListener>> {
    let mut listeners = Vec::with_capacity(addresses.len());
    for address in addresses {
        if address.ip().is_unspecified() {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "refusing to listen on every address"));
        }
        listeners.push(TcpListener::bind(address).await?);
    }
    Ok(listeners)
}

/// Serves `ctx` on `listeners` (from [`bind`]) on `runtime`.
pub fn serve(runtime: &tokio::runtime::Handle, listeners: Vec<TcpListener>, ctx: Ctx) -> Serving {
    let (stop, stopped) = watch::channel(());
    let ctx = Arc::new(ctx);
    let addresses = listeners.iter().filter_map(|listener| listener.local_addr().ok()).collect();
    for listener in listeners {
        runtime.spawn(accept(listener, Arc::clone(&ctx), stopped.clone()));
    }
    Serving { addresses, _stop: stop }
}

async fn accept(listener: TcpListener, ctx: Arc<Ctx>, mut stopped: watch::Receiver<()>) {
    let mut connections = JoinSet::new();
    loop {
        tokio::select! {
            _ = stopped.changed() => break,
            accepted = listener.accept() => {
                while connections.try_join_next().is_some() {}
                if let Ok((stream, _)) = accepted {
                    if connections.len() < CONNECTIONS_MAX {
                        connections.spawn(connection(stream, Arc::clone(&ctx)));
                    }
                }
            }
        }
    }
}

async fn connection(stream: TcpStream, ctx: Arc<Ctx>) {
    let service = service_fn(move |request| {
        let ctx = Arc::clone(&ctx);
        async move { Ok::<_, Infallible>(respond(&ctx, request).await) }
    });
    let _ = http1::Builder::new().timer(TokioTimer::new()).header_read_timeout(HEAD_TIMEOUT).serve_connection(TokioIo::new(stream), service).await;
}

fn header(request: &hyper::Request<Body>, name: header::HeaderName) -> Option<String> {
    request.headers().get(name).and_then(|value| value.to_str().ok()).map(str::to_owned)
}

async fn respond(ctx: &Ctx, request: hyper::Request<Body>) -> hyper::Response<Full<Bytes>> {
    let method = match *request.method() {
        hyper::Method::GET => Method::Get,
        hyper::Method::POST => Method::Post,
        _ => Method::Other,
    };
    let mut plain = Request {
        method: Some(method),
        path: request.uri().path().to_owned(),
        query: request.uri().query().unwrap_or_default().to_owned(),
        host: header(&request, header::HOST),
        origin: header(&request, header::ORIGIN),
        token: None,
        bearer: false,
        json: header(&request, header::CONTENT_TYPE).is_some_and(|kind| kind.split(';').next().is_some_and(|kind| kind.trim().eq_ignore_ascii_case("application/json"))),
        user_agent: header(&request, header::USER_AGENT).unwrap_or_default(),
        body: Vec::new(),
    };
    let bearer = header(&request, header::AUTHORIZATION).and_then(|value| value.strip_prefix("Bearer ").map(str::to_owned));
    match header(&request, header::COOKIE).as_deref().and_then(cookie_token) {
        Some(token) => plain.token = Some(token),
        None => (plain.token, plain.bearer) = (bearer.clone(), bearer.is_some()),
    }
    let deadline = if plain.path == "/api/state" { LONG_POLL + DEADLINE } else { DEADLINE };
    let answered = tokio::time::timeout(deadline, async {
        match tokio::time::timeout(BODY_TIMEOUT, Limited::new(request.into_body(), BODY_MAX).collect()).await {
            Ok(Ok(body)) => {
                plain.body = body.to_bytes().to_vec();
                handle(ctx, plain).await
            }
            Ok(Err(_)) => Response::failed(413, "too_large"),
            Err(_) => Response::failed(408, "too_slow"),
        }
    })
    .await;
    let Response { status, kind, body, cookie } = answered.unwrap_or_else(|_| Response::failed(503, "too_slow"));
    let mut out = hyper::Response::new(Full::new(Bytes::from(body)));
    *out.status_mut() = hyper::StatusCode::from_u16(status).unwrap_or(hyper::StatusCode::INTERNAL_SERVER_ERROR);
    let headers = out.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
    if let Some(value) = cookie.as_deref().map(set_cookie).and_then(|value| HeaderValue::from_str(&value).ok()) {
        headers.insert(header::SET_COOKIE, value);
    }
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self' data:; font-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::access::fakes::{Counting, MemoryStore, Still};
    use crate::domain::view::tests::{agent, approval};
    use crate::domain::view::PhoneView;
    use crate::infrastructure::desk::{channel, DeskFeed};

    const HOST: &str = "100.101.2.3:7311";

    fn ctx() -> (Ctx, DeskFeed) {
        let (desk, feed) = channel();
        let access = Access::new(Box::new(MemoryStore::default()), Box::new(Counting::default()), Box::new(Still::default()));
        (Ctx { access: Arc::new(access), desk: Arc::new(desk), host_name: "desk".into(), hosts: vec![HOST.into()] }, feed)
    }

    fn get(path: &str, token: Option<&str>) -> Request {
        Request { method: Some(Method::Get), path: path.into(), host: Some(HOST.into()), token: token.map(str::to_owned), ..Request::default() }
    }

    fn post(path: &str, token: Option<&str>, body: &str) -> Request {
        Request { method: Some(Method::Post), origin: Some(format!("http://{HOST}")), json: true, body: body.as_bytes().to_vec(), ..get(path, token) }
    }

    fn body(response: &Response) -> String {
        String::from_utf8_lossy(&response.body).into_owned()
    }

    async fn paired(ctx: &Ctx) -> String {
        let shown = ctx.access.offer().unwrap();
        let response = handle(ctx, post("/api/pair", None, &format!(r#"{{"secret":"{}"}}"#, shown.secret))).await;
        assert_eq!(response.status, 200, "{}", body(&response));
        // The token goes only to the cookie; the page's script never sees it.
        assert_eq!(body(&response), r#"{"paired":true}"#);
        response.cookie.expect("the cookie")
    }

    #[tokio::test]
    async fn the_token_lives_in_a_cookie_the_page_cannot_read() {
        let cookie = set_cookie("abc");
        assert!(cookie.starts_with("flashboard=abc;") && cookie.contains("HttpOnly") && cookie.contains("SameSite=Strict") && cookie.contains("Path=/"), "{cookie}");
        assert!(set_cookie("").contains("Max-Age=0"));
        assert_eq!(cookie_token("theme=dark; flashboard=abc"), Some("abc".into()));
        assert_eq!(cookie_token("flashboardx=abc"), None);
        assert_eq!(cookie_token("flashboard="), None);
    }

    #[tokio::test]
    async fn a_phone_paired_before_the_cookie_moves_its_token_there() {
        let (ctx, _feed) = ctx();
        let token = paired(&ctx).await;
        let old = Request { bearer: true, ..get("/api/state", Some(&token)) };
        assert_eq!(handle(&ctx, old).await.cookie.as_deref(), Some(token.as_str()));
        assert_eq!(handle(&ctx, get("/api/state", Some(&token))).await.cookie, None);
        // A removed phone's cookie is dropped.
        assert_eq!(handle(&ctx, get("/api/state", Some("guess"))).await.cookie.as_deref(), Some(""));
    }

    #[tokio::test]
    async fn only_its_own_host_and_same_origin_json_posts_get_through() {
        let (ctx, _feed) = ctx();
        assert_eq!(handle(&ctx, get("/", None)).await.status, 200);
        let rebound = Request { host: Some("evil.example:7311".into()), ..get("/", None) };
        assert_eq!(handle(&ctx, rebound).await.status, 403);
        let cross = Request { origin: Some("http://evil.example".into()), ..post("/api/pair", None, "{}") };
        assert_eq!(handle(&ctx, cross).await.status, 403);
        let form = Request { json: false, ..post("/api/pair", None, "{}") };
        assert_eq!(handle(&ctx, form).await.status, 403);
        assert_eq!(handle(&ctx, get("/api/pair", None)).await.status, 404);
    }

    #[tokio::test]
    async fn the_state_needs_a_paired_phone() {
        let (ctx, feed) = ctx();
        assert_eq!(handle(&ctx, get("/api/state", None)).await.status, 401);
        assert_eq!(handle(&ctx, get("/api/state", Some("guess"))).await.status, 401);
        let token = paired(&ctx).await;
        feed.publish(PhoneView::of(&[&agent(1, approval("rm x"), 30)]));
        let response = handle(&ctx, get("/api/state", Some(&token))).await;
        assert_eq!(response.status, 200);
        assert!(body(&response).contains(r#""command":"rm x""#), "{}", body(&response));
        assert!(body(&response).contains(r#""generation":1"#));
    }

    #[tokio::test(start_paused = true)]
    async fn the_state_is_held_until_it_changes() {
        let (ctx, feed) = ctx();
        let token = paired(&ctx).await;
        let held = Request { query: "since=0".into(), ..get("/api/state", Some(&token)) };
        let started = tokio::time::Instant::now();
        let response = handle(&ctx, held.clone()).await;
        assert_eq!(response.status, 200);
        assert!(started.elapsed() >= LONG_POLL);
        let ctx = Arc::new(ctx);
        let waiting = tokio::spawn({
            let ctx = Arc::clone(&ctx);
            async move { handle(&ctx, held).await }
        });
        tokio::time::sleep(Duration::from_secs(1)).await;
        feed.publish(PhoneView::of(&[&agent(1, approval("rm x"), 30)]));
        let response = waiting.await.unwrap();
        assert!(body(&response).contains(r#""generation":1"#));
    }

    #[tokio::test]
    async fn an_answer_goes_to_the_monitor_and_its_outcome_comes_back() {
        let (ctx, mut feed) = ctx();
        let token = paired(&ctx).await;
        let view = PhoneView::of(&[&agent(1, approval("rm x"), 30)]);
        let key = view.waiting[0].key.0.clone();
        feed.publish(view);
        let monitor = tokio::spawn(async move {
            let asked = feed.answers.recv().await.unwrap();
            let _ = asked.reply.send(Outcome::AnsweredInTerminal);
            asked.answer
        });
        let response = handle(&ctx, post("/api/answer", Some(&token), &format!(r#"{{"agent":1,"key":"{key}","reply":{{"kind":"allow_once"}}}}"#))).await;
        assert_eq!(body(&response), r#"{"outcome":"answered_in_terminal"}"#);
        assert_eq!(monitor.await.unwrap().agent.0, 1);
        let stale = handle(&ctx, post("/api/answer", Some(&token), r#"{"agent":1,"key":"0","reply":{"kind":"allow_once"}}"#)).await;
        assert_eq!(body(&stale), r#"{"outcome":"answered_elsewhere"}"#);
        let always = handle(&ctx, post("/api/answer", Some(&token), &format!(r#"{{"agent":1,"key":"{key}","reply":{{"kind":"allow_always"}}}}"#))).await;
        assert_eq!(always.status, 400);
    }
}
