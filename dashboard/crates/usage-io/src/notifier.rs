//! Desktop notifications (DESIGN 9.12, 8.8). The only module that may use `notify_rust`.

use jev_usage_core::alerts::{Alert, AlertLevel};
use jev_usage_core::ipc::HourCycle;
use jev_usage_core::port::Notifier;
use jev_usage_core::text::LocalTime;
use jev_usage_core::time::{Clock, UnixSeconds};
use std::sync::Arc;

/// The seam to the notification library, so the notifier is testable without a bus.
pub trait NotificationSink: Send + Sync {
    /// Shows one notification; false when it could not be delivered.
    fn deliver(&self, title: &str, body: &str, critical: bool) -> bool;
}

/// A notification that opens something when clicked ("Claude is waiting for you").
pub trait OpeningSink: Send + Sync {
    /// Shows one notification and calls `on_open` (on another thread) when it is clicked;
    /// false when it could not be delivered.
    fn deliver_opening(&self, title: &str, body: &str, on_open: Box<dyn FnOnce() + Send>) -> bool;
}

/// The production sink: app name Flashboard, the desktop-entry hint, urgency by level.
#[derive(Copy, Clone, Debug, Default)]
pub struct NotifyRustSink;

impl NotificationSink for NotifyRustSink {
    #[cfg(target_os = "linux")]
    fn deliver(&self, title: &str, body: &str, critical: bool) -> bool {
        use notify_rust::Urgency;
        let urgency = if critical {
            Urgency::Critical
        } else {
            Urgency::Normal
        };
        notify_rust::Notification::new()
            .appname("Flashboard")
            .summary(title)
            .body(body)
            .urgency(urgency)
            .show()
            .is_ok()
    }

    #[cfg(not(target_os = "linux"))]
    fn deliver(&self, title: &str, body: &str, _critical: bool) -> bool {
        // Unless told who is sending, the library asks macOS for an app called "use_default",
        // which opens a "Where is use_default?" dialog. Only the first call takes effect.
        #[cfg(target_os = "macos")]
        let _ = notify_rust::set_application("dev.jev.flashboard");
        notify_rust::Notification::new()
            .appname("Flashboard")
            .summary(title)
            .body(body)
            .show()
            .is_ok()
    }
}

impl OpeningSink for NotifyRustSink {
    #[cfg(target_os = "linux")]
    fn deliver_opening(&self, title: &str, body: &str, on_open: Box<dyn FnOnce() + Send>) -> bool {
        let shown = notify_rust::Notification::new()
            .appname("Flashboard")
            .summary(title)
            .body(body)
            .action("default", "Open Flashboard")
            .show();
        match shown {
            Ok(handle) => {
                std::thread::spawn(move || {
                    handle.wait_for_action(|action| {
                        if action == "default" {
                            on_open();
                        }
                    });
                });
                true
            }
            Err(_) => false,
        }
    }

    #[cfg(not(target_os = "linux"))]
    fn deliver_opening(&self, title: &str, body: &str, _on_open: Box<dyn FnOnce() + Send>) -> bool {
        self.deliver(title, body, false)
    }
}

/// The note shown once, on the first close to the tray.
pub const STILL_RUNNING: (&str, &str) = (
    "Flashboard is still running",
    "It's in the tray, keeping an eye on your limits. Turn this off in Settings › Startup & tray.",
);

/// Shows [`STILL_RUNNING`] on its own thread.
pub fn still_running_hint() {
    std::thread::spawn(|| {
        if !NotifyRustSink.deliver(STILL_RUNNING.0, STILL_RUNNING.1, false) {
            crate::diag::emit(crate::diag::DiagEvent::NotifyFailed);
        }
    });
}

/// Builds the text in `core::text::notification` and hands it to its own worker thread.
pub struct DesktopNotifier {
    local: Arc<dyn LocalTime>,
    clock: Arc<dyn Clock>,
    sink: Arc<dyn NotificationSink>,
}

impl DesktopNotifier {
    /// A notifier over the given zone conversion, clock and sink.
    pub fn new(
        local: Arc<dyn LocalTime>,
        clock: Arc<dyn Clock>,
        sink: Arc<dyn NotificationSink>,
    ) -> Self {
        Self { local, clock, sink }
    }
}

impl Notifier for DesktopNotifier {
    fn notify(&self, alert: &Alert, hour: HourCycle) {
        let now = UnixSeconds(self.clock.now().0 / 1000);
        let (title, body) =
            jev_usage_core::text::notification(alert, now, self.local.as_ref(), hour);
        let critical = matches!(alert.level, AlertLevel::Critical);
        let sink = Arc::clone(&self.sink);
        std::thread::spawn(move || {
            if !sink.deliver(&title, &body, critical) {
                crate::diag::emit(crate::diag::DiagEvent::NotifyFailed);
            }
        });
    }
}
