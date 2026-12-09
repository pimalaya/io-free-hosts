//! # Notify
//!
//! The notify modules of an application's catalogue, answering io-free's
//! `NotifySend` through the desktop's notification service. On the
//! freedesktop.org Notifications interface of the session bus, one per
//! D-Bus library: [`dbus`] over libdbus, [`zbus`] in Rust, each answering
//! `NotifySendError::Unavailable` when no service answers. On macOS and
//! Windows, `rust` over notify-rust, reaching the platform's notification
//! centre.

#[cfg(feature = "notify-dbus")]
pub mod dbus;
#[cfg(all(
    feature = "notify-rust",
    any(target_os = "macos", target_os = "windows")
))]
pub mod rust;
#[cfg(feature = "notify-zbus")]
pub mod zbus;
