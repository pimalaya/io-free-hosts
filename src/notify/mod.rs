//! # Notify
//!
//! The notify modules of an application's catalogue, answering io-free's
//! `NotifySend` through the desktop's notification service (the
//! freedesktop.org Notifications interface on the session bus), one per
//! D-Bus library: [`dbus`] over libdbus, [`zbus`] in Rust. Each answers
//! `NotifySendError::Unavailable` when no service answers.

#[cfg(feature = "notify-dbus")]
pub mod dbus;
#[cfg(feature = "notify-zbus")]
pub mod zbus;
