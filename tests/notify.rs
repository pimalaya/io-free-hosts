//! # Notify
//!
//! The notify modules without a session bus: each answers
//! `NotifySendError::Unavailable`, and the coroutine goes on. Each test
//! runs again in a child process whose session bus address leads nowhere,
//! so no desktop of the machine running it is ever notified.

#![cfg(any(feature = "notify-dbus", feature = "notify-zbus"))]

use std::{env, process::Command};

use io_free::notify::{NotifySendError, NotifySendParams};

/// A notification asking the alarm sound, so its hint is built too.
fn mail() -> NotifySendParams {
    NotifySendParams {
        summary: String::from("Mail"),
        body: String::from("2 new"),
        sound_name: Some(String::from("message-new-email")),
    }
}

/// Set in the child process a test runs in.
const NOTIFY_CHILD: &str = "IO_FREE_HOSTS_NOTIFY_CHILD";

/// Whether this process is the child of `test`; else runs `test` in a child
/// with no session bus and asserts it passed.
fn in_child(test: &str) -> bool {
    if env::var_os(NOTIFY_CHILD).is_some() {
        return true;
    }

    let output = Command::new(env::current_exe().unwrap())
        .args([test, "--exact", "--test-threads=1"])
        .env(NOTIFY_CHILD, "1")
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            "unix:path=/nonexistent/io-free-hosts",
        )
        .output()
        .unwrap();

    let shown = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{test} failed in its child:\n{shown}"
    );
    false
}

#[cfg(feature = "notify-dbus")]
#[test]
fn without_a_session_bus_dbus_answers_unavailable() {
    use io_free::{app, run::Run};

    if !in_child("without_a_session_bus_dbus_answers_unavailable") {
        return;
    }

    app! {
        notify: io_free_hosts::notify::dbus;
    }

    let mut app = App::new(&());
    let notify = |io: io_free::io::Io<AppVocab>| io.notify_send(mail());

    let first = app.run(notify);
    let again = app.run(notify);

    assert!(
        matches!(first, Err(NotifySendError::Unavailable)),
        "{first:?}"
    );
    assert!(
        matches!(again, Err(NotifySendError::Unavailable)),
        "{again:?}"
    );
}

#[cfg(feature = "notify-zbus")]
#[test]
fn without_a_session_bus_zbus_answers_unavailable() {
    use io_free::{app, run::Run};

    if !in_child("without_a_session_bus_zbus_answers_unavailable") {
        return;
    }

    app! {
        notify: io_free_hosts::notify::zbus;
    }

    let mut app = App::new(&());
    let notified = app.run(|io| io.notify_send(mail()));

    assert!(
        matches!(notified, Err(NotifySendError::Unavailable)),
        "{notified:?}"
    );
}

#[cfg(feature = "notify-zbus")]
#[test]
fn without_a_session_bus_zbus_answers_unavailable_asynchronously() {
    use io_free::{app_async, run::RunAsync};

    if !in_child("without_a_session_bus_zbus_answers_unavailable_asynchronously") {
        return;
    }

    app_async! {
        notify: io_free_hosts::notify::zbus;
    }

    let mut app = App::new(&());
    let notified = app.run(|io| io.notify_send(mail()));
    let notified = async_io::block_on(notified);

    assert!(
        matches!(notified, Err(NotifySendError::Unavailable)),
        "{notified:?}"
    );
}
