//! The badge on the app's dock or taskbar icon: how many agents wait on the person. One small
//! port ([`Badge`]) and an adapter per platform. Linux speaks the Unity launcher-entry
//! protocol over D-Bus, which GNOME's dock, KDE's task manager and most docks read; macOS sets
//! the dock tile's badge label. Windows is not built here (see the note on [`system`]).

use std::sync::Arc;

/// Shows a count on the app's icon.
pub trait Badge: Send + Sync {
    /// Shows `count` on the icon; `0` takes the badge away. Never blocks the caller.
    fn set(&self, count: u32);
}

/// No badge: a desktop with nowhere to show one, and the design's samples.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoBadge;

impl Badge for NoBadge {
    fn set(&self, _: u32) {}
}

/// The launcher entry's properties for `count`: the number and whether it shows. Pure.
pub fn launcher_properties(count: u32) -> (i64, bool) {
    (i64::from(count), count > 0)
}

/// The dock tile's label for `count`: none at `0`. Pure.
pub fn dock_label(count: u32) -> Option<String> {
    (count > 0).then(|| count.to_string())
}

/// The badge of this platform.
///
/// TODO(windows): `ITaskbarList3::SetOverlayIcon` is a COM call, which only `unsafe` code can
/// make, and this workspace sets `unsafe_code = "forbid"`. Windows uses [`NoBadge`] until a
/// shim is allowed; the tray's menu row and the header pill still show the count.
pub fn system() -> Arc<dyn Badge> {
    #[cfg(target_os = "linux")]
    {
        Arc::new(launcher::LauncherEntry::start())
    }
    #[cfg(target_os = "macos")]
    {
        Arc::new(dock::DockTile)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        Arc::new(NoBadge)
    }
}

#[cfg(target_os = "macos")]
mod dock {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    use objc2_foundation::NSString;

    use super::{dock_label, Badge};

    /// The dock tile's badge label. AppKit may only be called on the main thread, where the
    /// app's observers run; a call from elsewhere changes nothing.
    pub struct DockTile;

    impl Badge for DockTile {
        fn set(&self, count: u32) {
            let Some(main) = MainThreadMarker::new() else { return };
            let label = dock_label(count).map(|label| NSString::from_str(&label));
            NSApplication::sharedApplication(main).dockTile().setBadgeLabel(label.as_deref());
        }
    }
}

#[cfg(target_os = "linux")]
mod launcher {
    use std::collections::HashMap;
    use std::sync::mpsc::{channel, Sender};
    use std::sync::Mutex;

    use zbus::zvariant::Value;

    use super::{launcher_properties, Badge};

    /// The desktop entry the dock matches the app by (the window's app id).
    const APP_URI: &str = "application://flashboard.desktop";
    /// Any path under this prefix; the entry is named by `app_uri`, not by the path.
    const PATH: &str = "/com/canonical/unity/launcherentry/1";
    const INTERFACE: &str = "com.canonical.Unity.LauncherEntry";

    /// Sends `Update` signals from its own thread, so the UI thread never waits on D-Bus.
    pub struct LauncherEntry {
        counts: Mutex<Sender<u32>>,
    }

    impl LauncherEntry {
        /// Starts the sending thread. With no session bus it ends quietly and the badge is off.
        pub fn start() -> Self {
            let (counts, received) = channel::<u32>();
            std::thread::spawn(move || {
                let Ok(connection) = zbus::blocking::Connection::session() else { return };
                while let Ok(count) = received.recv() {
                    let (number, visible) = launcher_properties(count);
                    let properties: HashMap<&str, Value<'_>> = HashMap::from([("count", Value::from(number)), ("count-visible", Value::from(visible))]);
                    // A desktop with no dock listening is the common case: nothing to report.
                    connection.emit_signal(None::<&str>, PATH, INTERFACE, "Update", &(APP_URI, properties)).ok();
                }
            });
            Self { counts: Mutex::new(counts) }
        }
    }

    impl Badge for LauncherEntry {
        fn set(&self, count: u32) {
            if let Ok(counts) = self.counts.lock() {
                counts.send(count).ok();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_hides_the_badge() {
        assert_eq!(launcher_properties(0), (0, false));
        assert_eq!(launcher_properties(3), (3, true));
        assert_eq!(dock_label(0), None);
        assert_eq!(dock_label(3).as_deref(), Some("3"));
    }
}
