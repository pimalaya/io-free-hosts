---
cairn: log
change: notify-rust
landed: 2026-12-09
---

# Notifications on macOS and Windows

The `notify-rust` feature adds `notify::rust`, `NotifyRust` in the slot form of `notify::dbus`, serving `NotifySend` blocking through notify-rust's `Notification::show`. notify-rust 4.19 is a dependency of `cfg(any(target_os = "macos", target_os = "windows"))` only, with no feature, and the module carries the same cfg: on Linux and the BSDs notify-rust is a D-Bus client refusing to build without `z` or `d`, whose error tells no kind, which `notify::dbus` and `notify::zbus` already cover with `Unavailable`. A wrong pick there is a build error rather than a silent module. Every notify-rust error is `NotifySendError::Failed` (no public kind, no source); on macOS notify-rust sends as its handle drops and swallows its own error. `vendored` is unchanged. Asked by comodoro, whose hook notifications on macOS and Windows were lost since it moved onto `notify::dbus`.

## Tests

122 tests before and after with all features on Linux. tests/notify_rust.rs builds an `app!` holding `notify::rust` and sends nothing; it compiles on macOS and Windows only. No macOS or Windows target is installed here, so the module and that test were type-checked, clippy-clean and run on Linux in a scratch crate including src/notify/rust.rs against notify-rust 4.19 on its `d` backend: the API used (`Notification::new`, `summary`, `body`, `show`, `Error`) is the same on every platform. The macOS and Windows builds themselves are left to comodoro's release jobs.

Capabilities moved: notify ("Native notification centres" added, the two D-Bus requirements scoped to the D-Bus modules), features (`notify-rust`).
