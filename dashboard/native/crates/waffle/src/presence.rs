//! Whether any window is on screen. A tray app keeps its pages alive with every window closed;
//! the timers that only repaint (clocks, polls for a view nobody sees) wait here instead of
//! ticking, so a hidden app is asleep, not merely idle. The shell says when a window opens or
//! the last one closes ([`set_shown`]); a loop calls [`until_shown`] before each wait.
//!
//! Without a shell (examples, tests) nothing was ever said, and the app counts as shown.

use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Waker};

use gpui::{App, AsyncApp, Global};

/// The same fact for threads that are not the UI thread (a poller choosing how often to look).
static HIDDEN: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct Inner {
    hidden: bool,
    waiting: Vec<Waker>,
}

/// The shared state; one per app, kept as a global.
#[derive(Clone, Default)]
struct Presence(Rc<RefCell<Inner>>);

impl Global for Presence {}

/// Records that a window is on screen (`true`) or the last one went away (`false`), and wakes
/// everything waiting in [`until_shown`] when one appears.
pub fn set_shown(cx: &mut App, shown: bool) {
    if !cx.has_global::<Presence>() {
        cx.set_global(Presence::default());
    }
    cx.global::<Presence>().0.borrow_mut().set(shown);
}

impl Inner {
    fn set(&mut self, shown: bool) {
        self.hidden = !shown;
        HIDDEN.store(!shown, Ordering::Release);
        if shown {
            for waker in self.waiting.drain(..) {
                waker.wake();
            }
        }
    }
}

/// Whether a window is on screen now (true until the shell says otherwise).
pub fn is_shown(cx: &App) -> bool {
    !cx.try_global::<Presence>().is_some_and(|presence| presence.0.borrow().hidden)
}

/// Whether the app is hidden, readable from any thread (a poller slows down while it is).
pub fn is_hidden() -> bool {
    HIDDEN.load(Ordering::Acquire)
}

/// Resolves at once while a window is on screen, and otherwise when the next one opens. A
/// repaint loop awaits this before each timer, so it costs nothing while the app is hidden.
pub fn until_shown(cx: &AsyncApp) -> impl Future<Output = ()> {
    let presence = cx.update(|cx| cx.try_global::<Presence>().map(|presence| presence.0.clone()));
    Wait(presence)
}

struct Wait(Option<Rc<RefCell<Inner>>>);

impl Future for Wait {
    type Output = ();

    fn poll(self: Pin<&mut Self>, task: &mut Context<'_>) -> Poll<()> {
        let Some(presence) = &self.0 else { return Poll::Ready(()) };
        let mut inner = presence.borrow_mut();
        if inner.hidden {
            if !inner.waiting.iter().any(|waker| waker.will_wake(task.waker())) {
                inner.waiting.push(task.waker().clone());
            }
            Poll::Pending
        } else {
            Poll::Ready(())
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;
    use std::sync::Arc;
    use std::task::Wake;

    use super::*;

    struct Counter(AtomicUsize);

    impl Wake for Counter {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn a_waiter_sleeps_while_hidden_and_wakes_once_when_a_window_opens() {
        let inner = Rc::new(RefCell::new(Inner::default()));
        let counter = Arc::new(Counter(AtomicUsize::new(0)));
        let waker = Waker::from(Arc::clone(&counter));
        let mut task = Context::from_waker(&waker);
        let mut wait = Wait(Some(Rc::clone(&inner)));

        assert_eq!(Pin::new(&mut wait).poll(&mut task), Poll::Ready(()), "shown until told otherwise");
        inner.borrow_mut().set(false);
        assert!(is_hidden());
        assert_eq!(Pin::new(&mut wait).poll(&mut task), Poll::Pending);
        assert_eq!(counter.0.load(Ordering::SeqCst), 0);
        inner.borrow_mut().set(true);
        assert!(!is_hidden());
        assert_eq!(counter.0.load(Ordering::SeqCst), 1);
        assert_eq!(Pin::new(&mut wait).poll(&mut task), Poll::Ready(()));
    }

    #[test]
    fn without_a_shell_nobody_waits() {
        let waker = Waker::from(Arc::new(Counter(AtomicUsize::new(0))));
        let mut task = Context::from_waker(&waker);
        assert_eq!(Pin::new(&mut Wait(None)).poll(&mut task), Poll::Ready(()));
    }
}
