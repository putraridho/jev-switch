//! One Flashboard at a time: the first launch listens on a per-user socket (a Unix socket in
//! the runtime folder; a loopback port, written to a file in the app's folder, on Windows),
//! and a second launch only knocks on it and exits, so the first brings its window forward.
//! The knock carries nothing: the second launch's arguments and folder are never sent.

use std::io;
use std::path::{Path, PathBuf};

/// The file the first launch listens on (Unix) or keeps its port in (Windows).
const NAME: &str = "flashboard.instance";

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
}

impl Listener {
    /// Calls `knocked` (on the listener's own thread) for each later launch.
    pub fn serve(self, knocked: impl Fn() + Send + 'static) {
        // Without the thread, later launches knock unheard and simply run on their own.
        let _ = std::thread::Builder::new().name("flashboard-instance".into()).spawn(move || {
            for stream in self.socket.incoming() {
                // A knock is the connection itself; drop it unread.
                if stream.is_ok() {
                    knocked();
                }
            }
        });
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

#[cfg(unix)]
fn claim_at(path: &Path) -> io::Result<Claim> {
    use std::os::unix::net::{UnixListener, UnixStream};
    if UnixStream::connect(path).is_ok() {
        return Ok(Claim::Second);
    }
    // Nobody answers: a socket left by a launch that crashed.
    let _ = std::fs::remove_file(path);
    Ok(Claim::First(Listener { socket: UnixListener::bind(path)? }))
}

#[cfg(not(unix))]
fn claim_at(path: &Path) -> io::Result<Claim> {
    use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
    use std::time::Duration;
    let port = std::fs::read_to_string(path).ok().and_then(|text| text.trim().parse::<u16>().ok());
    if let Some(port) = port {
        let at = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        if TcpStream::connect_timeout(&at, Duration::from_millis(300)).is_ok() {
            return Ok(Claim::Second);
        }
    }
    let socket = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    std::fs::write(path, socket.local_addr()?.port().to_string())?;
    Ok(Claim::First(Listener { socket }))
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
}
