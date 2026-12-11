//! One Flashboard at a time: the first launch listens on a per-user socket (a Unix socket in
//! the runtime folder; a loopback port, written to a file in the app's folder, on Windows),
//! and a second launch only knocks on it and exits, so the first brings its window forward.
//! The knock carries nothing: the second launch's arguments and folder are never sent.
//!
//! A Flashboard that is quitting gives its claim up first ([`Release::release`]): the file
//! goes, so a launch made while it shuts down claims the instance itself and opens its own
//! window, and a knock that reached it anyway is answered "going away", so the knocking launch
//! tries again instead of leaving for a window that never comes.

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// The file the first launch listens on (Unix) or keeps its port in (Windows).
const NAME: &str = "flashboard.instance";

/// The one byte a quitting Flashboard answers a knock with. Any other answer, or none (a
/// Flashboard from before this answer existed closes the knock unanswered), means "shown".
const GOING_AWAY: u8 = b'q';

/// How long a knocking launch waits for the answer.
const ANSWER_WAIT: Duration = Duration::from_millis(500);

/// How often a launch knocks on a Flashboard that answered "going away" before it takes the
/// instance over, and how long it waits between knocks.
const RETRIES: u32 = 20;
const RETRY_WAIT: Duration = Duration::from_millis(100);

/// What claiming the instance found.
pub enum Claim {
    /// No other Flashboard runs: this one listens; each knock is one call of the callback
    /// given to [`Listener::serve`].
    First(Listener),
    /// Another Flashboard runs and was asked to show its window.
    Second,
}

/// The first launch's listener.
pub struct Listener {
    #[cfg(unix)]
    socket: std::os::unix::net::UnixListener,
    #[cfg(not(unix))]
    socket: std::net::TcpListener,
    release: Release,
}

/// Gives the claim up when the app starts to quit.
#[derive(Clone)]
pub struct Release {
    path: PathBuf,
    quitting: Arc<AtomicBool>,
}

impl Release {
    /// Removes the claim's file, then answers every later knock "going away". Call it once
    /// quitting begins, before the shutdown work.
    pub fn release(&self) {
        // The file first: a launch can't reach this one any more, so it never sees the
        // answer and can't remove a newer launch's file by mistake.
        if !self.quitting.swap(true, Ordering::SeqCst) {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

impl Listener {
    /// The handle that gives this claim up at quit.
    pub fn release(&self) -> Release {
        self.release.clone()
    }

    /// Calls `knocked` (on the listener's own thread) for each later launch, unless the app
    /// is quitting.
    pub fn serve(self, knocked: impl Fn() + Send + 'static) {
        let Listener { socket, release } = self;
        // Without the thread, later launches knock unheard and simply run on their own.
        let _ = std::thread::Builder::new().name("flashboard-instance".into()).spawn(move || {
            for stream in socket.incoming() {
                // A knock is the connection itself; nothing is read from it.
                let Ok(mut stream) = stream else { continue };
                if release.quitting.load(Ordering::SeqCst) {
                    let _ = stream.write_all(&[GOING_AWAY]);
                } else {
                    drop(stream);
                    knocked();
                }
            }
        });
    }
}

/// What a knock found.
enum Knock {
    /// Nobody listens: the claim is free (or a socket left by a crash).
    Nobody,
    /// A running Flashboard took the knock and shows its window.
    Shown,
    /// A Flashboard took the knock while quitting.
    GoingAway,
}

/// Reads the answer to a knock.
fn answer(mut stream: impl Read) -> Knock {
    let mut byte = [0u8; 1];
    match stream.read(&mut byte) {
        Ok(1) if byte[0] == GOING_AWAY => Knock::GoingAway,
        _ => Knock::Shown,
    }
}

/// The folder the claim lives in: the runtime folder (per user, 0700) where there is one,
/// else the app's folder.
fn folder() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|dir| dir.is_dir()).or_else(jev_usage_io::wiring::app_dir)
}

/// Claims the instance; `None` when there is nowhere to put the claim (then every launch
/// runs on its own).
pub fn claim() -> Option<Claim> {
    let path = folder()?.join(NAME);
    claim_at(&path).ok()
}

/// Knocks until a Flashboard shows its window or the claim is free; a Flashboard that keeps
/// answering "going away" is taken over.
fn claim_at(path: &Path) -> io::Result<Claim> {
    for _ in 0..RETRIES {
        match knock(path) {
            Knock::Shown => return Ok(Claim::Second),
            Knock::Nobody => return take(path),
            Knock::GoingAway => std::thread::sleep(RETRY_WAIT),
        }
    }
    take(path)
}

#[cfg(unix)]
fn knock(path: &Path) -> Knock {
    match std::os::unix::net::UnixStream::connect(path) {
        Ok(stream) => {
            let _ = stream.set_read_timeout(Some(ANSWER_WAIT));
            answer(stream)
        }
        Err(_) => Knock::Nobody,
    }
}

#[cfg(unix)]
fn take(path: &Path) -> io::Result<Claim> {
    // Nobody answers: a socket left by a launch that crashed, or by one that is quitting.
    let _ = std::fs::remove_file(path);
    let socket = std::os::unix::net::UnixListener::bind(path)?;
    Ok(Claim::First(Listener { socket, release: Release { path: path.to_owned(), quitting: Arc::default() } }))
}

#[cfg(not(unix))]
fn knock(path: &Path) -> Knock {
    use std::net::{Ipv4Addr, SocketAddr, TcpStream};
    let port = std::fs::read_to_string(path).ok().and_then(|text| text.trim().parse::<u16>().ok());
    let Some(port) = port else { return Knock::Nobody };
    let at = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    match TcpStream::connect_timeout(&at, Duration::from_millis(300)) {
        Ok(stream) => {
            let _ = stream.set_read_timeout(Some(ANSWER_WAIT));
            answer(stream)
        }
        Err(_) => Knock::Nobody,
    }
}

#[cfg(not(unix))]
fn take(path: &Path) -> io::Result<Claim> {
    use std::net::{Ipv4Addr, TcpListener};
    let socket = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    std::fs::write(path, socket.local_addr()?.port().to_string())?;
    Ok(Claim::First(Listener { socket, release: Release { path: path.to_owned(), quitting: Arc::default() } }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    #[test]
    fn the_second_claim_knocks_on_the_first() {
        let dir = std::env::temp_dir().join(format!("flashboard-instance-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap_or_default();
        let path = dir.join(NAME);
        let Ok(Claim::First(listener)) = claim_at(&path) else {
            panic!("the first claim listens");
        };
        let knocks = Arc::new(AtomicUsize::new(0));
        let seen = Arc::clone(&knocks);
        listener.serve(move || {
            seen.fetch_add(1, Ordering::SeqCst);
        });
        assert!(matches!(claim_at(&path), Ok(Claim::Second)));
        let began = Instant::now();
        while knocks.load(Ordering::SeqCst) == 0 && began.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(knocks.load(Ordering::SeqCst), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_socket_left_by_a_crash_is_taken_over() {
        let dir = std::env::temp_dir().join(format!("flashboard-instance-stale-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap_or_default();
        let path = dir.join(NAME);
        drop(std::os::unix::net::UnixListener::bind(&path));
        assert!(path.exists(), "the dead socket stays behind");
        assert!(matches!(claim_at(&path), Ok(Claim::First(_))));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_launch_while_the_first_quits_claims_the_instance_itself() {
        let dir = std::env::temp_dir().join(format!("flashboard-instance-quit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap_or_default();
        let path = dir.join(NAME);
        let Ok(Claim::First(listener)) = claim_at(&path) else {
            panic!("the first claim listens");
        };
        let release = listener.release();
        let knocks = Arc::new(AtomicUsize::new(0));
        let seen = Arc::clone(&knocks);
        listener.serve(move || {
            seen.fetch_add(1, Ordering::SeqCst);
        });
        release.release();
        assert!(matches!(claim_at(&path), Ok(Claim::First(_))), "the relaunch opens its own window");
        assert_eq!(knocks.load(Ordering::SeqCst), 0, "the quitting one is not asked to show a window");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_knock_that_reaches_a_quitting_flashboard_is_told_it_is_going_away() {
        assert!(matches!(answer(&[GOING_AWAY][..]), Knock::GoingAway));
        // An older Flashboard closes the knock unanswered: it shows its window.
        assert!(matches!(answer(&[][..]), Knock::Shown));
    }

    #[cfg(unix)]
    #[test]
    fn a_relaunch_takes_over_a_flashboard_that_keeps_going_away() {
        let dir = std::env::temp_dir().join(format!("flashboard-instance-going-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap_or_default();
        let path = dir.join(NAME);
        let Ok(Claim::First(listener)) = claim_at(&path) else {
            panic!("the first claim listens");
        };
        // Quitting, but its file is still there: the knock is answered "going away".
        listener.release.quitting.store(true, Ordering::SeqCst);
        listener.serve(|| panic!("a quitting Flashboard shows no window"));
        assert!(matches!(claim_at(&path), Ok(Claim::First(_))));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
