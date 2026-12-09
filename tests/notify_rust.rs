//! # Notify rust
//!
//! The notify module over notify-rust, taken by a catalogue but never
//! asked: macOS and Windows have no session bus to point nowhere, so a
//! notification sent here would reach the desktop running the tests.

#![cfg(all(
    feature = "notify-rust",
    any(target_os = "macos", target_os = "windows")
))]

use io_free::app;

#[test]
fn a_catalogue_takes_notify_rust() {
    app! {
        notify: io_free_hosts::notify::rust;
    }

    let _app = App::new(&());
}
