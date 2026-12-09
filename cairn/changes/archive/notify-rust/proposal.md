---
cairn: change
id: notify-rust
status: landed
created: 2026-12-09
---

# Notifications on macOS and Windows

## Why

The notify modules speak D-Bus only. comodoro (and carillon after it) showed hook notifications with notify-rust, which also reaches the native notification centres of macOS and Windows; since comodoro moved onto `notify::dbus` (its commit 36aab9c), a hook notification on macOS or Windows finds no service and is only logged. notify-rust was kept off Linux because its error exposes no kind, so an absent service cannot be told from a failure there.

## What

- A `notify-rust` feature and a blocking `notify::rust` module in the slot form of `notify::dbus` (`impl io_free::app::Module`, `Module<'a>`, `Slot`), serving `NotifySend` with `Serve` through `Notification::show`.
- notify-rust is a dependency of macOS and Windows only, with no feature: its backends there (mac-notification-sys, tauri-winrt-notification) need none, and `vendored` stays unaffected.
- The module exists on macOS and Windows only. Elsewhere notify-rust is a D-Bus client that refuses to build without its `z` or `d` feature, and whose error tells no kind: it would duplicate `notify::dbus` and `notify::zbus` while losing `Unavailable`. A module present everywhere would need that backend on Linux and the BSDs, or would answer `Unavailable` there and hide a wrong pick; a cfg'd module turns the wrong pick into a build error.
- Every notify-rust error is `NotifySendError::failed`: its `Error` has no public kind and no source, so no absence can be told on either platform. On macOS notify-rust sends as its handle drops and keeps that error to itself.

## Consumers

comodoro picks `notify::rust` on macOS and Windows, `notify::dbus` elsewhere. No other consumer moves.
