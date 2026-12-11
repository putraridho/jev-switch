//! The desktop's notifications for the agents' banners. On Linux each one is shown over the
//! freedesktop notification service, remembered by its id, and closed again when its question
//! is answered elsewhere. macOS and Windows show it through the shared sink and cannot take it
//! back (it stays in their notification centre until read).

use std::sync::Arc;

use jev_usage_io::notifier::OpeningSink;

use super::banners::{Banner, BannerKey};

/// Shows and takes back the agents' banners. Neither call blocks the caller.
pub trait BannerSink: Send + Sync {
    /// Shows `banner`, and calls `on_open` (on another thread) when it is clicked.
    fn show(&self, banner: &Banner, on_open: Box<dyn FnOnce() + Send>);
    /// Takes back the banner with `key`, if it is still there.
    fn withdraw(&self, key: BannerKey);
}

/// A sink that can show but not take back: the shared one, on its own thread.
pub struct Plain(pub Arc<dyn OpeningSink>);

impl BannerSink for Plain {
    fn show(&self, banner: &Banner, on_open: Box<dyn FnOnce() + Send>) {
        let (sink, title, body) = (Arc::clone(&self.0), banner.title.clone(), banner.body.clone());
        std::thread::spawn(move || {
            if !sink.deliver_opening(&title, &body, on_open) {
                jev_usage_io::diag::emit(jev_usage_io::diag::DiagEvent::NotifyFailed);
            }
        });
    }

    fn withdraw(&self, _: BannerKey) {}
}

/// This platform's sink.
pub fn system() -> Arc<dyn BannerSink> {
    #[cfg(target_os = "linux")]
    {
        Arc::new(freedesktop::Freedesktop::default())
    }
    #[cfg(not(target_os = "linux"))]
    {
        Arc::new(Plain(Arc::new(jev_usage_io::notifier::NotifyRustSink)))
    }
}

#[cfg(target_os = "linux")]
mod freedesktop {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex, PoisonError};

    use super::{Banner, BannerKey, BannerSink};

    const SERVICE: &str = "org.freedesktop.Notifications";
    const PATH: &str = "/org/freedesktop/Notifications";

    /// The banners on screen by key, with the service's id once it has answered (`None` while
    /// it is being shown: a banner taken back then is closed as soon as it shows).
    #[derive(Default)]
    pub struct Freedesktop {
        ids: Arc<Mutex<HashMap<BannerKey, Option<u32>>>>,
    }

    impl BannerSink for Freedesktop {
        fn show(&self, banner: &Banner, on_open: Box<dyn FnOnce() + Send>) {
            let (ids, key, title, body) = (Arc::clone(&self.ids), banner.key, banner.title.clone(), banner.body.clone());
            ids.lock().unwrap_or_else(PoisonError::into_inner).insert(key, None);
            std::thread::spawn(move || {
                let shown = notify_rust::Notification::new().appname("Flashboard").summary(&title).body(&body).action("default", "Open Flashboard").show();
                let Ok(handle) = shown else {
                    jev_usage_io::diag::emit(jev_usage_io::diag::DiagEvent::NotifyFailed);
                    return;
                };
                let still_wanted = match ids.lock().unwrap_or_else(PoisonError::into_inner).get_mut(&key) {
                    Some(id) => {
                        *id = Some(handle.id());
                        true
                    }
                    None => false,
                };
                if !still_wanted {
                    handle.close();
                    return;
                }
                let id = handle.id();
                handle.wait_for_action(|action| {
                    if action == "default" {
                        on_open();
                    }
                });
                let mut ids = ids.lock().unwrap_or_else(PoisonError::into_inner);
                if ids.get(&key) == Some(&Some(id)) {
                    ids.remove(&key);
                }
            });
        }

        fn withdraw(&self, key: BannerKey) {
            let Some(Some(id)) = self.ids.lock().unwrap_or_else(PoisonError::into_inner).remove(&key) else { return };
            std::thread::spawn(move || {
                if let Ok(bus) = zbus::blocking::Connection::session() {
                    bus.call_method(Some(SERVICE), PATH, Some(SERVICE), "CloseNotification", &(id,)).ok();
                }
            });
        }
    }
}
