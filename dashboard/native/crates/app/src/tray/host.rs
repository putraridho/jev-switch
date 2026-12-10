//! Is something there to show the tray icon? macOS and Windows always have a menu bar or a
//! notification area; a Linux desktop has one only while a StatusNotifier host is
//! registered (KDE, GNOME with the AppIndicator extension, Waybar's tray module…). Asked each
//! time, never cached: a host can come and go.

/// Whether this desktop shows tray icons right now; `None` when it can't be told (no session
/// bus). Blocks on a D-Bus round trip on Linux: call it off the UI thread.
pub fn present() -> Option<bool> {
    #[cfg(target_os = "linux")]
    {
        ask_bus()
    }
    #[cfg(not(target_os = "linux"))]
    {
        Some(true)
    }
}

/// `org.kde.StatusNotifierWatcher`'s `IsStatusNotifierHostRegistered` property; `Some(false)`
/// when no watcher runs.
#[cfg(target_os = "linux")]
fn ask_bus() -> Option<bool> {
    const WATCHER: &str = "org.kde.StatusNotifierWatcher";
    let connection = zbus::blocking::Connection::session().ok()?;
    let reply = connection.call_method(
        Some(WATCHER),
        "/StatusNotifierWatcher",
        Some("org.freedesktop.DBus.Properties"),
        "Get",
        &(WATCHER, "IsStatusNotifierHostRegistered"),
    );
    let Ok(reply) = reply else {
        return Some(false);
    };
    let value: zbus::zvariant::OwnedValue = reply.body().deserialize().ok()?;
    Some(bool::try_from(value).unwrap_or(false))
}
