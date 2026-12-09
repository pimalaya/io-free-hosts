//! # Env
//!
//! `env::std` as the env module of a catalogue: the process's variables,
//! an unset one answered `None`, one that is not valid Unicode failing.

#![cfg(all(feature = "env", feature = "std"))]

use std::env;

use io_free::{app, run::Run};

app! {
    env: io_free_hosts::env::std;
}

#[test]
fn a_variable_reads_as_the_process_has_it() {
    let mut app = App::new(&());

    let path = app.run(|io| io.env_get("PATH".into()));
    let unset = app.run(|io| io.env_get("IO_FREE_HOSTS_SURELY_UNSET".into()));

    assert_eq!(path, Ok(env::var("PATH").ok()));
    assert_eq!(unset, Ok(None));
}

/// Set, to a value that is not UTF-8, in the child process the test runs
/// in.
#[cfg(unix)]
const ENV_NOT_UNICODE: &str = "IO_FREE_HOSTS_ENV_NOT_UNICODE";

/// A value that is not valid Unicode fails, told from an unset variable.
/// The test runs again in a child process holding such a variable.
#[cfg(unix)]
#[test]
fn a_variable_not_unicode_fails() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt, process::Command};

    use io_free::env::EnvGetError;

    let test = "a_variable_not_unicode_fails";

    if env::var_os(ENV_NOT_UNICODE).is_none() {
        let output = Command::new(env::current_exe().unwrap())
            .args([test, "--exact", "--test-threads=1"])
            .env(
                ENV_NOT_UNICODE,
                OsStr::from_bytes(b"socks5://al\xffice@host"),
            )
            .output()
            .unwrap();

        let shown = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success(),
            "{test} failed in its child:\n{shown}"
        );
        return;
    }

    let mut app = App::new(&());
    let value = app.run(|io| io.env_get(ENV_NOT_UNICODE.into()));

    assert_eq!(value, Err(EnvGetError::NotUnicode));
}
