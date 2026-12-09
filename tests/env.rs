//! # Env
//!
//! `env::std` as the env module of a catalogue: the process's variables,
//! an unset one answered `None`.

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

    assert_eq!(path, env::var("PATH").ok());
    assert_eq!(unset, None);
}
