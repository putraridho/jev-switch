//! One page in the headless browser, over its DevTools socket: commands out, and a reader thread
//! that keeps the latest frame, address, server state and console counts. The protocol's JSON
//! stays in this file; the pane sees only [`Page`].

use std::collections::HashMap;
use std::io;
use std::process::Child;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine as _;
use serde::Serialize;

use super::launch::Started;
use super::wire::{self, Call, Enabled, FrameAck, HistoryEntry, Incoming, Metrics, Mouse, Navigate, NoParams, Screencast};
use super::ws::{self, Receiver, Sender};
use crate::application::ports::{Encoding, Frame, Page, Wake};
use crate::domain::preview::{Console, Server, Width};

/// How long the browser has to close when asked, before it is killed.
const CLOSE_WAIT: Duration = Duration::from_secs(2);

/// What a command's answer is for, when the reader has to act on it.
#[derive(Clone, Copy, Debug)]
enum Awaiting {
    /// `Page.navigate`: an `errorText` means the server didn't answer.
    Navigate,
    /// `Page.getNavigationHistory`, to step back (-1) or forward (+1).
    History(i64),
    /// A domain turned on while attaching: the page waits for every one before its first
    /// navigation, whose events a domain still turning on would miss.
    Enable,
    /// `Emulation.setDeviceMetricsOverride`: once the page has its new size, the screencast is
    /// started afresh for a frame at it.
    Resized,
}

/// What the reader keeps for the pane.
#[derive(Default)]
struct State {
    url: String,
    server: Server,
    console: Console,
    frame: Option<Arc<Frame>>,
    sequence: u64,
    /// The page's size in CSS pixels, as the last frame said.
    css: (f64, f64),
    watching: bool,
    awaiting: HashMap<u64, Awaiting>,
    /// Domains asked to turn on that haven't answered yet.
    enabling: usize,
}

/// The socket's writing half, shared by the page and its reader (which acks frames).
struct Link {
    sender: Mutex<Sender>,
    next: AtomicU64,
    state: Mutex<State>,
    wake: Wake,
}

impl Link {
    /// Sends `method` with `params`; its id.
    fn call(&self, method: &str, params: impl Serialize) -> u64 {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let Ok(message) = serde_json::to_string(&Call { id, method, params }) else { return id };
        if let Ok(mut sender) = self.sender.lock() {
            let _ = sender.send(&message);
        }
        id
    }

    /// Sends `method` and remembers what its answer is for.
    fn call_awaiting(&self, method: &str, params: impl Serialize, awaiting: Awaiting) {
        // Hold the state while sending, so the answer can't come before it's expected.
        let Ok(mut state) = self.state.lock() else { return };
        let id = self.call(method, params);
        state.awaiting.insert(id, awaiting);
    }

    fn with_state(&self, f: impl FnOnce(&mut State)) {
        if let Ok(mut state) = self.state.lock() {
            f(&mut state);
        }
    }
}

/// A page you and Claude use in the headless browser.
pub struct ChromePage {
    link: Arc<Link>,
    child: Mutex<Option<Child>>,
    profile: std::path::PathBuf,
}

impl ChromePage {
    /// Connects to `started`'s page and turns on what the pane reads: frames, navigation,
    /// requests and the console.
    pub fn attach(started: Started, wake: Wake) -> io::Result<Self> {
        let Started { mut child, profile, port, page_path } = started;
        let (sender, receiver) = match ws::connect(port, &page_path) {
            Ok(halves) => halves,
            Err(why) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = std::fs::remove_dir_all(&profile);
                return Err(why);
            }
        };
        let link = Arc::new(Link { sender: Mutex::new(sender), next: AtomicU64::new(1), state: Mutex::new(State { watching: true, ..State::default() }), wake });
        let reader = Arc::clone(&link);
        std::thread::Builder::new().name("preview-browser".into()).spawn(move || read(receiver, &reader))?;
        const DOMAINS: [&str; 4] = ["Page.enable", "Network.enable", "Runtime.enable", "Log.enable"];
        link.with_state(|s| s.enabling = DOMAINS.len());
        for domain in DOMAINS {
            link.call_awaiting(domain, NoParams {}, Awaiting::Enable);
        }
        // Without this a loaded machine navigated before the Page domain was on, and the page
        // never heard where it had gone.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while link.state.lock().is_ok_and(|s| s.enabling > 0) && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let page = Self { link, child: Mutex::new(Some(child)), profile };
        page.resize(Width::Desktop, (1280, 800));
        Ok(page)
    }

    fn screencast(&self, on: bool) {
        if on {
            start_screencast(&self.link);
        } else {
            self.link.call("Page.stopScreencast", NoParams {});
        }
    }

    /// A fraction of the page in CSS pixels, from the last frame's size.
    fn at(&self, x: f32, y: f32) -> (f64, f64) {
        let (w, h) = self.link.state.lock().map(|s| s.css).unwrap_or_default();
        (f64::from(x) * w, f64::from(y) * h)
    }

    /// The server is being asked again: a page that was down is starting, until it answers.
    fn asking(&self) {
        self.link.with_state(|s| {
            if matches!(s.server, Server::None | Server::Down) {
                s.server = Server::Starting;
            }
        });
        (self.link.wake)();
    }
}

/// The DOM key and Windows key code for keys that act rather than type.
fn key_code(key: &str) -> Option<i64> {
    Some(match key {
        "Backspace" => 8,
        "Tab" => 9,
        "Enter" => 13,
        "Escape" => 27,
        "PageUp" => 33,
        "PageDown" => 34,
        "End" => 35,
        "Home" => 36,
        "ArrowLeft" => 37,
        "ArrowUp" => 38,
        "ArrowRight" => 39,
        "ArrowDown" => 40,
        "Delete" => 46,
        _ => return None,
    })
}

impl Page for ChromePage {
    fn go(&self, url: &str) {
        self.asking();
        self.link.call_awaiting("Page.navigate", Navigate { url }, Awaiting::Navigate);
    }

    fn reload(&self) {
        self.asking();
        self.link.call("Page.reload", NoParams {});
    }

    fn back(&self) {
        self.link.call_awaiting("Page.getNavigationHistory", NoParams {}, Awaiting::History(-1));
    }

    fn forward(&self) {
        self.link.call_awaiting("Page.getNavigationHistory", NoParams {}, Awaiting::History(1));
    }

    fn click(&self, x: f32, y: f32) {
        let (x, y) = self.at(x, y);
        for kind in ["mouseMoved", "mousePressed", "mouseReleased"] {
            self.link.call("Input.dispatchMouseEvent", Mouse { kind, x, y, button: Some("left"), click_count: Some(1), delta_x: None, delta_y: None });
        }
    }

    fn key(&self, key: &str, text: Option<&str>) {
        let code = key_code(key);
        let text = if key == "Enter" { Some("\r") } else { text.filter(|t| !t.is_empty() && !t.chars().any(char::is_control)) };
        let down = wire::Key { kind: "keyDown", key, code: code.map(|_| key), windows_virtual_key_code: code, text };
        self.link.call("Input.dispatchKeyEvent", down);
        self.link.call("Input.dispatchKeyEvent", wire::Key { kind: "keyUp", key, code: code.map(|_| key), windows_virtual_key_code: code, text: None });
    }

    fn scroll(&self, x: f32, y: f32, dy: f32) {
        let (x, y) = self.at(x, y);
        self.link.call("Input.dispatchMouseEvent", Mouse { kind: "mouseWheel", x, y, button: None, click_count: None, delta_x: Some(0.0), delta_y: Some(f64::from(dy)) });
    }

    fn resize(&self, width: Width, fit: (u32, u32)) {
        let (w, h) = width.size().unwrap_or(fit);
        let phone = width == Width::Phone;
        // A screencast sends a frame only when the page paints, and Chrome refuses a second start
        // while one runs ("Screencast is already active"), so a start sent with the size did
        // nothing: on a busy machine the page could paint before the capture began and never
        // send a frame. The size's answer restarts the screencast instead (see `answered`).
        self.link.call_awaiting("Emulation.setDeviceMetricsOverride", Metrics { width: w.max(1), height: h.max(1), device_scale_factor: 1.0, mobile: phone }, Awaiting::Resized);
        self.link.call("Emulation.setTouchEmulationEnabled", Enabled { enabled: phone });
        self.link.call("Emulation.setEmitTouchEventsForMouse", Enabled { enabled: phone });
    }

    fn url(&self) -> String {
        self.link.state.lock().map(|s| s.url.clone()).unwrap_or_default()
    }

    fn frame(&self) -> Option<Arc<Frame>> {
        self.link.state.lock().ok()?.frame.clone()
    }

    fn server(&self) -> Server {
        self.link.state.lock().map(|s| s.server).unwrap_or_default()
    }

    fn console(&self) -> Console {
        self.link.state.lock().map(|s| s.console).unwrap_or_default()
    }

    fn set_watching(&self, watching: bool) {
        let was = self.link.state.lock().map(|mut s| std::mem::replace(&mut s.watching, watching)).unwrap_or(watching);
        if was != watching {
            self.screencast(watching);
        }
    }

    fn close(&self) {
        let Some(mut child) = self.child.lock().ok().and_then(|mut c| c.take()) else { return };
        // Asked to close, the browser takes its helper processes down with it; killed, they
        // can outlive it for a moment and keep writing to the profile.
        self.link.call("Browser.close", NoParams {});
        let asked = Instant::now();
        while matches!(child.try_wait(), Ok(None)) && asked.elapsed() < CLOSE_WAIT {
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = child.kill();
        let _ = child.wait();
        if let Ok(mut sender) = self.link.sender.lock() {
            sender.close();
        }
        for _ in 0..10 {
            if std::fs::remove_dir_all(&self.profile).is_ok() || !self.profile.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for ChromePage {
    fn drop(&mut self) {
        self.close();
    }
}

/// Asks for the page's frames, one per paint, each acked by the reader.
fn start_screencast(link: &Link) {
    link.call("Page.startScreencast", Screencast { format: "jpeg", quality: 80, every_nth_frame: 1 });
}

/// Stops the screencast and starts it again: a fresh capture sends a frame of the page as it is
/// now, at its current size, even when nothing on it paints again. Sent after the size's answer,
/// the start always comes after the size.
fn restart_screencast(link: &Link) {
    link.call("Page.stopScreencast", NoParams {});
    start_screencast(link);
}

/// Reads the socket until it closes, keeping the state and waking the pane.
fn read(mut receiver: Receiver, link: &Link) {
    while let Ok(text) = receiver.next() {
        let Ok(message) = serde_json::from_str::<Incoming>(&text) else { continue };
        if handle(message, link) {
            (link.wake)();
        }
    }
}

/// Acts on one message; whether the pane has something new to read.
fn handle(message: Incoming, link: &Link) -> bool {
    if let Some(id) = message.id {
        return answered(id, message.result, link);
    }
    let params = message.params;
    match message.method.as_deref().unwrap_or_default() {
        "Page.screencastFrame" => {
            if let Some(session_id) = params.session_id {
                link.call("Page.screencastFrameAck", FrameAck { session_id });
            }
            let Some(bytes) = params.data.and_then(|d| base64::engine::general_purpose::STANDARD.decode(d).ok()) else { return false };
            let css = params.metadata.map(|m| (m.device_width, m.device_height)).unwrap_or_default();
            let Ok(mut state) = link.state.lock() else { return false };
            if !state.watching {
                return false;
            }
            state.sequence += 1;
            state.css = css;
            state.frame = Some(Arc::new(Frame { width: css.0.round() as u32, height: css.1.round() as u32, encoding: Encoding::Jpeg, bytes: Arc::new(bytes), sequence: state.sequence }));
            true
        }
        "Page.frameNavigated" => {
            let Some(frame) = params.frame.filter(|f| f.parent_id.is_none()) else { return false };
            let Ok(mut state) = link.state.lock() else { return false };
            match frame.unreachable_url {
                Some(unreachable) => {
                    state.url = unreachable;
                    state.server = Server::Down;
                }
                None => {
                    state.url = frame.url;
                    state.server = Server::Up;
                }
            }
            true
        }
        "Page.navigatedWithinDocument" => {
            let Ok(mut state) = link.state.lock() else { return false };
            state.url = params.url.unwrap_or_default();
            true
        }
        "Network.requestWillBeSent" => count(link, |c| c.requests += 1),
        "Runtime.exceptionThrown" => count(link, |c| c.errors += 1),
        "Runtime.consoleAPICalled" if params.kind.as_deref() == Some("error") => count(link, |c| c.errors += 1),
        "Log.entryAdded" if params.entry.is_some_and(|e| e.level == "error") => count(link, |c| c.errors += 1),
        _ => false,
    }
}

fn count(link: &Link, f: impl FnOnce(&mut Console)) -> bool {
    link.with_state(|s| f(&mut s.console));
    true
}

/// A command's answer, when it was awaited.
fn answered(id: u64, result: wire::Answer, link: &Link) -> bool {
    let Some(awaiting) = link.state.lock().ok().and_then(|mut s| s.awaiting.remove(&id)) else { return false };
    match awaiting {
        Awaiting::Navigate => {
            if result.error_text.is_some_and(|e| !e.is_empty()) {
                link.with_state(|s| s.server = Server::Down);
                return true;
            }
            false
        }
        Awaiting::Enable => {
            link.with_state(|s| s.enabling = s.enabling.saturating_sub(1));
            false
        }
        Awaiting::Resized => {
            if link.state.lock().is_ok_and(|s| s.watching) {
                restart_screencast(link);
            }
            false
        }
        Awaiting::History(step) => {
            let at = result.current_index.unwrap_or(0) + step;
            if let Some(entry) = usize::try_from(at).ok().and_then(|i| result.entries.get(i)) {
                link.call("Page.navigateToHistoryEntry", HistoryEntry { entry_id: entry.id });
            }
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_that_act_carry_a_code_and_letters_do_not() {
        assert_eq!(key_code("Enter"), Some(13));
        assert_eq!(key_code("ArrowDown"), Some(40));
        assert_eq!(key_code("a"), None);
    }
}
