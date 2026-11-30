//! The one place that waits for a wall-clock instant (DESIGN 7.1).

use jev_usage_core::time::UnixMillis;
use std::future::Future;
use std::pin::Pin;

/// Why a wait ended.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum Wake {
    /// The deadline was reached.
    Due,
    /// The wall clock was set; every deadline must be recomputed.
    ClockChanged,
}

/// The future a wait returns.
pub type TimerFuture<'a> = Pin<Box<dyn Future<Output = Wake> + Send + 'a>>;

/// Waits for a wall-clock instant, so a deadline is still right after a suspend.
pub trait WallTimer: Send + Sync {
    /// Resolves when the wall clock reaches `deadline`, or when it is set.
    fn sleep_until(&self, deadline: UnixMillis) -> TimerFuture<'_>;
}

/// The real timer: an absolute `CLOCK_REALTIME` timerfd with cancel-on-set, waited on a
/// blocking thread (tokio's `AsyncFd` is unsound/deprecated in the pinned tokio). The thread
/// polls the timerfd beside an eventfd that the future signals when it is dropped, so a wait
/// that loses a `select!` frees its thread at once instead of parking it until the deadline.
#[derive(Debug, Default)]
pub struct SystemTimer {
    _private: (),
}

impl SystemTimer {
    /// A timer on the system's wall clock.
    pub fn new() -> Self {
        Self { _private: () }
    }
}

/// Signals the waiting thread when the wait's future is dropped.
#[cfg(target_os = "linux")]
struct CancelOnDrop(std::sync::Arc<rustix::fd::OwnedFd>);

#[cfg(target_os = "linux")]
impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        let _ = rustix::io::write(&*self.0, &1_u64.to_ne_bytes());
    }
}

/// Waits on `timer` until it fires, the clock is set, or `cancel` is signalled.
#[cfg(target_os = "linux")]
fn wait_blocking(timer: &rustix::fd::OwnedFd, cancel: &rustix::fd::OwnedFd) -> Wake {
    use rustix::event::{poll, PollFd, PollFlags};
    loop {
        let mut fds = [
            PollFd::new(timer, PollFlags::IN),
            PollFd::new(cancel, PollFlags::IN),
        ];
        match poll(&mut fds, None) {
            Ok(_) => {}
            Err(rustix::io::Errno::INTR) => continue,
            Err(_) => return Wake::ClockChanged,
        }
        let [timer_ready, cancel_ready] = fds;
        if !cancel_ready.revents().is_empty() {
            // The future is gone: nobody reads the answer.
            return Wake::Due;
        }
        if timer_ready.revents().is_empty() {
            continue;
        }
        let mut buf = [0_u8; 8];
        return match rustix::io::read(timer, &mut buf) {
            Ok(_) => Wake::Due,
            Err(rustix::io::Errno::AGAIN | rustix::io::Errno::INTR) => continue,
            Err(_) => Wake::ClockChanged,
        };
    }
}

impl WallTimer for SystemTimer {
    #[cfg(target_os = "linux")]
    fn sleep_until(&self, deadline: UnixMillis) -> TimerFuture<'_> {
        use rustix::event::{eventfd, EventfdFlags};
        use rustix::time::{
            timerfd_create, timerfd_settime, Itimerspec, TimerfdClockId, TimerfdFlags,
            TimerfdTimerFlags, Timespec,
        };
        let secs = i64::try_from(deadline.0 / 1000).unwrap_or(i64::MAX);
        let nanos = i64::try_from((deadline.0 % 1000).saturating_mul(1_000_000)).unwrap_or(0);
        Box::pin(async move {
            let Ok(fd) = timerfd_create(
                TimerfdClockId::Realtime,
                TimerfdFlags::CLOEXEC | TimerfdFlags::NONBLOCK,
            ) else {
                return Wake::ClockChanged;
            };
            let spec = Itimerspec {
                it_interval: Timespec {
                    tv_sec: 0,
                    tv_nsec: 0,
                },
                it_value: Timespec {
                    tv_sec: secs,
                    tv_nsec: nanos,
                },
            };
            if timerfd_settime(
                &fd,
                TimerfdTimerFlags::ABSTIME | TimerfdTimerFlags::CANCEL_ON_SET,
                &spec,
            )
            .is_err()
            {
                return Wake::ClockChanged;
            }
            let Ok(cancel) = eventfd(0, EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK) else {
                return Wake::ClockChanged;
            };
            let cancel = std::sync::Arc::new(cancel);
            let _guard = CancelOnDrop(std::sync::Arc::clone(&cancel));
            tokio::task::spawn_blocking(move || wait_blocking(&fd, &cancel))
                .await
                .unwrap_or(Wake::ClockChanged)
        })
    }

    #[cfg(not(target_os = "linux"))]
    fn sleep_until(&self, deadline: UnixMillis) -> TimerFuture<'_> {
        Box::pin(async move {
            loop {
                let now_ms = u64::try_from(
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |d| d.as_millis()),
                )
                .unwrap_or(u64::MAX);
                if now_ms >= deadline.0 {
                    return Wake::Due;
                }
                let remain_ms = deadline.0.saturating_sub(now_ms).min(1_000);
                tokio::time::sleep(std::time::Duration::from_millis(remain_ms)).await;
            }
        })
    }
}

#[cfg(feature = "test-support")]
pub use fake::FakeTimer;

#[cfg(feature = "test-support")]
mod fake {
    use super::{TimerFuture, Wake, WallTimer};
    use crate::clock::{ClockMove, FakeClock};
    use jev_usage_core::time::{Clock, UnixMillis};
    use std::sync::Arc;

    /// Resolves when its `FakeClock` reaches the deadline (feature `test-support`).
    #[derive(Debug)]
    pub struct FakeTimer {
        clock: Arc<FakeClock>,
    }

    impl FakeTimer {
        /// A timer that follows `clock`.
        pub fn new(clock: Arc<FakeClock>) -> Arc<Self> {
            Arc::new(Self { clock })
        }
    }

    impl WallTimer for FakeTimer {
        fn sleep_until(&self, deadline: UnixMillis) -> TimerFuture<'_> {
            let clock = Arc::clone(&self.clock);
            Box::pin(async move {
                let mut moves = clock.moves();
                loop {
                    if clock.now() >= deadline {
                        return Wake::Due;
                    }
                    match moves.changed().await {
                        Ok(()) => {
                            if clock.now() >= deadline {
                                return Wake::Due;
                            }
                            if *moves.borrow() == ClockMove::Set {
                                return Wake::ClockChanged;
                            }
                        }
                        Err(_) => return Wake::ClockChanged,
                    }
                }
            })
        }
    }
}
