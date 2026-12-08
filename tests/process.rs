//! # Process
//!
//! `ProcessHostStd` running real programs: their input, output and exit code,
//! and a program failing to start.

#![cfg(all(feature = "process", feature = "std", unix))]

use io_free::process::ProcessCommand;
use io_free_hosts::process::std::ProcessHostStd;

fn command(argv: &[&str], stdin: &[u8]) -> ProcessCommand {
    ProcessCommand {
        argv: argv.iter().map(|arg| String::from(*arg)).collect(),
        stdin: stdin.to_vec(),
    }
}

#[test]
fn a_program_reads_its_input_and_reports_its_output() {
    let host = ProcessHostStd::default();
    let script = "cat; echo oops >&2; exit 3";

    let output = host.exec(command(&["/bin/sh", "-c", script], b"hello"));

    assert_eq!(output.status, Some(3));
    assert_eq!(output.stdout, b"hello");
    assert_eq!(output.stderr, b"oops\n");
}

#[test]
fn a_program_given_nothing_reads_nothing() {
    let host = ProcessHostStd { terminal: false };

    let output = host.exec(command(&["/bin/sh", "-c", "cat; echo done"], b""));

    assert_eq!(output.status, Some(0));
    assert_eq!(output.stdout, b"done\n");
}

#[test]
fn a_program_failing_to_start_says_why() {
    let host = ProcessHostStd::default();

    let output = host.exec(command(&["/nonexistent/program"], b""));
    assert_eq!(output.status, None);
    assert!(!output.stderr.is_empty());

    let output = host.exec(command(&[], b""));
    assert_eq!(output.status, None);
    assert_eq!(output.stderr, b"Empty command");
}
