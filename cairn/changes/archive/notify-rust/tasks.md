---
cairn: tasks
change: notify-rust
---

- [x] `notify-rust` feature, notify-rust 4.19 under `cfg(any(target_os = "macos", target_os = "windows"))` with no feature
- [x] src/notify/rust.rs: `NotifyRust`, `Module<'a>`, `Slot`, `Serve<NotifySend>`, every error `Failed`
- [x] tests/notify_rust.rs: a catalogue takes the module, nothing sent (macOS and Windows only)
- [x] The module and that test type-checked and run on Linux in a scratch crate including src/notify/rust.rs, notify-rust on its `d` backend (no cross target installed)
- [x] Spec notify.md and features.md, CHANGELOG, log
