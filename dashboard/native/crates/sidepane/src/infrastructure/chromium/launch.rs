//! Finding an installed Chromium-family browser and starting it headless with a DevTools port.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::Duration;

/// How long a browser has to say where its DevTools port is.
const START_WAIT: Duration = Duration::from_secs(20);

/// How long its first page has to show up after that.
const PAGE_WAIT: Duration = Duration::from_secs(10);

/// How long one ask of the DevTools port waits for its answer before it is asked again.
const ANSWER_WAIT: Duration = Duration::from_secs(2);

/// Names a Chromium-family browser goes by on `PATH`, best first.
const NAMES: [&str; 7] = ["google-chrome", "google-chrome-stable", "chromium", "chromium-browser", "microsoft-edge", "microsoft-edge-stable", "chrome"];

/// Where the browsers install themselves outside `PATH`.
fn places() -> Vec<PathBuf> {
    let mut places = Vec::new();
    if cfg!(target_os = "macos") {
        for app in ["Google Chrome.app/Contents/MacOS/Google Chrome", "Chromium.app/Contents/MacOS/Chromium", "Microsoft Edge.app/Contents/MacOS/Microsoft Edge"] {
            places.push(Path::new("/Applications").join(app));
            if let Some(home) = std::env::var_os("HOME") {
                places.push(Path::new(&home).join("Applications").join(app));
            }
        }
    }
    if cfg!(windows) {
        for root in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"].iter().filter_map(std::env::var_os) {
            let root = PathBuf::from(root);
            places.push(root.join(r"Google\Chrome\Application\chrome.exe"));
            places.push(root.join(r"Microsoft\Edge\Application\msedge.exe"));
            places.push(root.join(r"Chromium\Application\chrome.exe"));
        }
    }
    places
}

fn on_path(tool: &str) -> Option<PathBuf> {
    let name = if cfg!(windows) { format!("{tool}.exe") } else { tool.to_owned() };
    std::env::split_paths(&std::env::var_os("PATH")?).map(|dir| dir.join(&name)).find(|p| p.is_file())
}

/// The browser to use: `FLASHBOARD_BROWSER` when it names a file, else the first of the usual
/// names on `PATH`, else the usual install places. `None` when there is none.
pub fn find() -> Option<PathBuf> {
    if let Some(chosen) = std::env::var_os("FLASHBOARD_BROWSER").map(PathBuf::from) {
        return chosen.is_file().then_some(chosen);
    }
    NAMES.iter().find_map(|name| on_path(name)).or_else(|| places().into_iter().find(|p| p.is_file()))
}

/// A started browser: its process, its throwaway profile and the page socket's port and path.
pub struct Started {
    /// The browser's process.
    pub child: Child,
    /// Its profile folder, removed when the page closes.
    pub profile: PathBuf,
    /// The DevTools port on 127.0.0.1.
    pub port: u16,
    /// The first page's socket path (`/devtools/page/<id>`).
    pub page_path: String,
}

/// Whether this process runs as root, where Chromium refuses its sandbox (containers, CI).
fn as_root() -> bool {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::MetadataExt;
        std::fs::metadata("/proc/self").is_ok_and(|m| m.uid() == 0)
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

/// The flags the browser starts with: headless, its own profile, a DevTools port the system
/// picks, and none of the first-run, sync or update traffic.
fn flags(profile: &Path) -> Vec<String> {
    let mut flags: Vec<String> = [
        "--headless",
        "--remote-debugging-port=0",
        "--no-first-run",
        "--no-default-browser-check",
        "--disable-background-networking",
        "--disable-component-update",
        "--disable-sync",
        "--disable-extensions",
        "--hide-scrollbars",
        "--mute-audio",
        "--window-size=1280,800",
    ]
    .iter()
    .map(|f| (*f).to_owned())
    .collect();
    flags.push(format!("--user-data-dir={}", profile.display()));
    if as_root() {
        flags.push("--no-sandbox".to_owned());
    }
    flags.push("about:blank".to_owned());
    flags
}

/// The port in Chromium's "DevTools listening on ws://127.0.0.1:PORT/devtools/browser/…" line.
pub fn port_in(line: &str) -> Option<u16> {
    let rest = line.split("DevTools listening on ws://").nth(1)?;
    let host_port = rest.split('/').next()?;
    host_port.rsplit(':').next()?.trim().parse().ok()
}

/// The page socket's path in `/json/list`'s answer: the first `"type": "page"` entry.
pub fn page_path_in(list: &str) -> Option<String> {
    let targets: Vec<super::wire::Target> = serde_json::from_str(list).ok()?;
    let url = targets.into_iter().find(|t| t.kind == "page")?.web_socket_debugger_url?;
    let after_scheme = url.strip_prefix("ws://")?;
    Some(after_scheme[after_scheme.find('/')?..].to_owned())
}

/// `GET path` on the DevTools port; the body. Chromium keeps the connection open, so the body
/// is read by its `Content-Length`.
fn http_get(port: u16, path: &str) -> io::Result<String> {
    let mut stream = TcpStream::connect(("127.0.0.1", port))?;
    stream.set_read_timeout(Some(ANSWER_WAIT))?;
    write!(stream, "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n")?;
    let mut reader = BufReader::new(stream);
    let mut length = 0usize;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line == "\r\n" {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().unwrap_or(0);
            }
        }
    }
    let mut body = vec![0u8; length.min(1 << 20)];
    reader.read_exact(&mut body)?;
    String::from_utf8(body).map_err(io::Error::other)
}

/// The path of the first page the browser on `port` lists, asking again until `wait` is up.
/// The page can show up a moment after the port does, and a browser still starting (Windows
/// runners most of all) can take the connection and answer late, so a failed ask is not the end.
fn first_page(port: u16, wait: Duration) -> io::Result<String> {
    let asked = std::time::Instant::now();
    loop {
        let why = match http_get(port, "/json/list") {
            Ok(list) => match page_path_in(&list) {
                Some(page_path) => return Ok(page_path),
                None => io::Error::other("the browser has no page"),
            },
            Err(why) => why,
        };
        if asked.elapsed() > wait {
            return Err(why);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

static PROFILES: AtomicU64 = AtomicU64::new(0);

/// The start of each throwaway profile's folder name; the app's process id follows it.
const PROFILE_PREFIX: &str = "flashboard-preview-";

/// The app's process id in a profile folder's name (`flashboard-preview-<pid>-<n>`).
fn owner_of(name: &str) -> Option<u32> {
    name.strip_prefix(PROFILE_PREFIX)?.split('-').next()?.parse().ok()
}

/// The browser's process id in its profile's `SingletonLock` link (`<host>-<pid>`).
fn browser_in_lock(target: &str) -> Option<u32> {
    target.rsplit('-').next()?.parse().ok()
}

/// Whether process `pid` runs and its command line names `needle` (`ps`, Unix only).
fn runs_with(pid: u32, needle: &str) -> bool {
    let Ok(out) = Command::new("ps").args(["-ww", "-p", &pid.to_string(), "-o", "command="]).stderr(Stdio::null()).output() else { return false };
    let command = String::from_utf8_lossy(&out.stdout);
    out.status.success() && !command.trim().is_empty() && command.contains(needle)
}

/// Ends the browsers an earlier run left behind when it didn't quit cleanly (killed, crashed):
/// each profile whose app is gone, the browser still using it, and the folder. A process is
/// only stopped when its command line names that profile.
fn sweep() {
    if !cfg!(unix) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) else { return };
    let me = std::process::id();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(owner) = owner_of(&name) else { continue };
        if owner == me || runs_with(owner, "") {
            continue;
        }
        let profile = entry.path();
        let lock = std::fs::read_link(profile.join("SingletonLock")).ok();
        if let Some(browser) = lock.as_deref().and_then(|t| browser_in_lock(&t.to_string_lossy())) {
            if runs_with(browser, &profile.to_string_lossy()) {
                let _ = Command::new("kill").arg(browser.to_string()).status();
                std::thread::sleep(Duration::from_millis(200));
            }
        }
        let _ = std::fs::remove_dir_all(&profile);
    }
}

static SWEPT: std::sync::Once = std::sync::Once::new();

/// Starts `program` headless and finds its first page. On failure nothing is left running.
pub fn start(program: &Path) -> io::Result<Started> {
    SWEPT.call_once(sweep);
    let profile = std::env::temp_dir().join(format!("{PROFILE_PREFIX}{}-{}", std::process::id(), PROFILES.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&profile)?;
    let mut command = Command::new(program);
    command.args(flags(&profile)).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command.spawn()?;
    let found = (|| {
        let stderr = child.stderr.take().ok_or_else(|| io::Error::other("no stderr"))?;
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new().name("preview-browser-log".into()).spawn(move || {
            let mut sent = false;
            // Read every line, so the browser never blocks on a full pipe.
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                if !sent {
                    if let Some(port) = port_in(&line) {
                        let _ = tx.send(port);
                        sent = true;
                    }
                }
            }
        })?;
        let port = rx.recv_timeout(START_WAIT).map_err(|_| io::Error::other("the browser didn't start"))?;
        Ok((port, first_page(port, PAGE_WAIT)?))
    })();
    match found {
        Ok((port, page_path)) => Ok(Started { child, profile, port, page_path }),
        Err(why) => {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_dir_all(&profile);
            Err(why)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A DevTools port that takes the first ask and never answers it, then lists one page to
    /// every later ask. Each ask is read to its end before the answer: a socket closed with
    /// part of the ask unread is reset, and the reset can reach the client before the answer.
    fn slow_then_listing() -> u16 {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let (silent, _) = listener.accept().unwrap();
            let body = r#"[{"type":"page","webSocketDebuggerUrl":"ws://127.0.0.1:9/devtools/page/P1"}]"#;
            for answered in listener.incoming() {
                let Ok(mut answered) = answered else { continue };
                let mut ask = Vec::new();
                let mut chunk = [0u8; 1024];
                while !ask.windows(4).any(|w| w == b"\r\n\r\n") {
                    match answered.read(&mut chunk) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => ask.extend_from_slice(&chunk[..n]),
                    }
                }
                let _ = write!(answered, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}", body.len());
                let _ = answered.flush();
            }
            drop(silent);
        });
        port
    }

    #[test]
    fn a_late_answer_is_asked_again() {
        assert_eq!(first_page(slow_then_listing(), Duration::from_secs(10)).unwrap(), "/devtools/page/P1");
    }

    #[test]
    fn a_port_that_never_answers_fails_once_the_wait_is_up() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let started = std::time::Instant::now();
        assert!(first_page(port, Duration::from_millis(100)).is_err());
        assert!(started.elapsed() < Duration::from_secs(10));
        drop(listener);
    }

    #[test]
    fn the_port_comes_from_the_listening_line() {
        assert_eq!(port_in("\nDevTools listening on ws://127.0.0.1:38211/devtools/browser/4f1e-9a"), Some(38211));
        assert_eq!(port_in("[0101/000000.1:ERROR] something else"), None);
    }

    #[test]
    fn the_page_socket_is_the_first_page_entry() {
        let list = r#"[{"type":"service_worker","webSocketDebuggerUrl":"ws://127.0.0.1:9/devtools/page/W"},
                       {"type":"page","url":"about:blank","webSocketDebuggerUrl":"ws://127.0.0.1:9/devtools/page/AB12"}]"#;
        assert_eq!(page_path_in(list).as_deref(), Some("/devtools/page/AB12"));
        assert_eq!(page_path_in("[]"), None);
    }

    #[test]
    fn a_left_profile_names_its_app_and_its_browser() {
        assert_eq!(owner_of("flashboard-preview-6238-0"), Some(6238));
        assert_eq!(owner_of("flashboard-other"), None);
        assert_eq!(browser_in_lock("vm-name-6264"), Some(6264));
    }

    #[test]
    fn the_profile_is_throwaway_and_the_page_starts_blank() {
        let flags = flags(Path::new("/tmp/p"));
        assert!(flags.contains(&"--user-data-dir=/tmp/p".to_owned()));
        assert!(flags.contains(&"--remote-debugging-port=0".to_owned()));
        assert_eq!(flags.last().map(String::as_str), Some("about:blank"));
    }
}
