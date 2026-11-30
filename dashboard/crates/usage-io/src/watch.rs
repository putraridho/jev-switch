//! The file watch that signals the gateway-log source (DESIGN 7.2).

use jev_usage_core::port::SourceId;
use std::ffi::OsString;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::task::AbortHandle;

/// Dropping it stops the watch and its re-arm timer.
#[derive(Debug)]
pub struct WatchGuard {
    stop: Arc<AtomicBool>,
    handle: AbortHandle,
}

impl Drop for WatchGuard {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.handle.abort();
    }
}

/// The watch's timings.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct WatchOptions {
    /// The throttle: the first event arms this timer and the signal is sent when it fires.
    pub coalesce: Duration,
    /// The first wait before re-arming a lost watch.
    pub rearm_first: Duration,
    /// The longest wait between re-arm attempts.
    pub rearm_max: Duration,
}

impl Default for WatchOptions {
    /// 1.5 s, 1 min, 15 min.
    fn default() -> Self {
        Self {
            coalesce: Duration::from_millis(1500),
            rearm_first: Duration::from_mins(1),
            rearm_max: Duration::from_mins(15),
        }
    }
}

/// inotify: `MODIFY` on the file, and `CREATE | MOVED_TO | MOVED_FROM | DELETE` on the parent
/// directory filtered to the file name. Any of those directory events (a rotation, a delete
/// and recreate) re-arms the file watch at once, so the new file's appends are seen. The read is a blocking `read` on a blocking thread
/// (tokio's `AsyncFd` is unsound/deprecated in the pinned tokio, so no stream adapter is
/// used). Throttled: the first event arms `coalesce`, the signal is sent when it fires.
/// Never fails: when the directory is missing or the watch is lost it re-arms itself at
/// 1, 2, 4 … 15 min and signals once when armed. A queue overflow is a signal.
pub fn watch_file(
    path: &Path,
    id: SourceId,
    tx: mpsc::Sender<SourceId>,
    opts: WatchOptions,
    rt: &tokio::runtime::Handle,
) -> WatchGuard {
    let path = path.to_path_buf();
    let file_name = path.file_name().map(OsString::from);
    let stop = Arc::new(AtomicBool::new(false));
    let stop_worker = Arc::clone(&stop);
    let handle = rt.spawn(async move {
        let _ = tokio::task::spawn_blocking(move || {
            watch_blocking(&path, file_name.as_deref(), id, &tx, opts, &stop_worker);
        })
        .await;
    });
    WatchGuard {
        stop,
        handle: handle.abort_handle(),
    }
}

/// What ended one armed watch.
#[cfg(target_os = "linux")]
enum Rearm {
    /// The file was created, moved, rotated or deleted: arm again at once, so the new file's
    /// appends are seen (the old `MODIFY` watch follows the old inode).
    Now,
    /// The watch could not be set up or was lost: arm again after the backoff.
    Later,
    /// The receiver is gone or the guard was dropped.
    Stop,
}

#[cfg(target_os = "linux")]
fn watch_blocking(
    path: &Path,
    file_name: Option<&std::ffi::OsStr>,
    id: SourceId,
    tx: &mpsc::Sender<SourceId>,
    opts: WatchOptions,
    stop: &AtomicBool,
) {
    let mut rearm = opts.rearm_first;
    // Set after a lost or failed arm: the next successful one signals, since appends may
    // have been missed meanwhile.
    let mut missed = false;
    loop {
        if stop.load(Ordering::SeqCst) {
            return;
        }
        match watch_armed(path, file_name, id, tx, opts, stop, &mut missed) {
            Rearm::Stop => return,
            Rearm::Now => rearm = opts.rearm_first,
            Rearm::Later => {
                missed = true;
                std::thread::sleep(rearm);
                rearm = next_rearm(rearm, opts);
            }
        }
    }
}

/// Arms the watches once and reads events until the file is replaced or the watch is lost.
/// A directory that does not exist (yet) is `Later`, never a read that blocks forever.
#[cfg(target_os = "linux")]
fn watch_armed(
    path: &Path,
    file_name: Option<&std::ffi::OsStr>,
    id: SourceId,
    tx: &mpsc::Sender<SourceId>,
    opts: WatchOptions,
    stop: &AtomicBool,
    missed: &mut bool,
) -> Rearm {
    use inotify::{EventMask, Inotify, WatchMask};

    let Ok(mut inotify) = Inotify::init() else {
        return Rearm::Later;
    };
    let dir_wd = path.parent().and_then(|parent| {
        inotify
            .watches()
            .add(
                parent,
                WatchMask::CREATE
                    | WatchMask::MOVED_TO
                    | WatchMask::MOVED_FROM
                    | WatchMask::DELETE
                    | WatchMask::DELETE_SELF
                    | WatchMask::MOVE_SELF,
            )
            .ok()
    });
    if dir_wd.is_none() {
        return Rearm::Later;
    }
    let file_wd = inotify.watches().add(path, WatchMask::MODIFY).ok();
    if std::mem::take(missed) && tx.blocking_send(id).is_err() {
        return Rearm::Stop;
    }
    let mut buffer = [0_u8; 4096];
    loop {
        if stop.load(Ordering::SeqCst) {
            return Rearm::Stop;
        }
        let Ok(events) = inotify.read_events_blocking(&mut buffer) else {
            return Rearm::Later;
        };
        let (mut hit, mut replaced, mut lost) = (false, false, false);
        for event in events {
            if event.mask.contains(EventMask::Q_OVERFLOW) {
                hit = true;
                continue;
            }
            let on_dir = dir_wd.as_ref().is_some_and(|wd| event.wd == *wd);
            if on_dir && event.mask.intersects(EventMask::DELETE_SELF | EventMask::MOVE_SELF) {
                lost = true;
                continue;
            }
            let on_file = file_wd.as_ref().is_some_and(|wd| event.wd == *wd);
            if on_file {
                hit |= event.mask.contains(EventMask::MODIFY);
                // The file's inode went away (deleted or rotated): follow the new one.
                replaced |= event.mask.contains(EventMask::IGNORED);
            } else if on_dir && event.name.is_some() && event.name == file_name {
                hit = true;
                replaced = true;
            }
        }
        if hit || replaced || lost {
            std::thread::sleep(opts.coalesce);
            if tx.blocking_send(id).is_err() {
                return Rearm::Stop;
            }
        }
        if lost {
            return Rearm::Later;
        }
        if replaced {
            return Rearm::Now;
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn watch_blocking(
    path: &Path,
    _file_name: Option<&std::ffi::OsStr>,
    id: SourceId,
    tx: &mpsc::Sender<SourceId>,
    opts: WatchOptions,
    stop: &AtomicBool,
) {
    let signature = || {
        std::fs::metadata(path)
            .ok()
            .map(|m| (m.len(), m.modified().ok()))
    };
    // The state at arm time is the baseline: only a later change is a signal.
    let mut last_sig = signature();
    let poll_interval = opts.coalesce.max(Duration::from_millis(250));
    while !stop.load(Ordering::SeqCst) {
        std::thread::sleep(poll_interval);
        let sig = signature();
        if sig != last_sig {
            last_sig = sig;
            if tx.blocking_send(id).is_err() {
                return;
            }
        }
    }
}

#[cfg(any(target_os = "linux", test))]
fn next_rearm(current: Duration, opts: WatchOptions) -> Duration {
    current.saturating_mul(2).min(opts.rearm_max)
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::disallowed_types,
    clippy::disallowed_macros
)]
mod tests {
    use super::*;

    #[test]
    fn default_options_are_the_design_values() {
        let opts = WatchOptions::default();
        assert_eq!(opts.coalesce, Duration::from_millis(1500));
        assert_eq!(opts.rearm_first.as_secs(), 60);
        assert_eq!(opts.rearm_max.as_secs(), 900);
    }

    #[test]
    fn rearm_doubles_to_the_maximum() {
        let opts = WatchOptions::default();
        assert_eq!(next_rearm(Duration::from_mins(1), opts).as_secs(), 120);
        assert_eq!(next_rearm(Duration::from_mins(8), opts).as_secs(), 900);
    }
}
