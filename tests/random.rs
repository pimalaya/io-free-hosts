//! # Random
//!
//! `RandomHost` through `answer_bytes`: exactly the bytes asked, drawn from
//! the operating system's secure source.

#![cfg(feature = "random")]

use std::pin::pin;

use io_free::{
    buffer::ReadBufferNone,
    io::Io,
    pump::{Pump, PumpState},
    random::{RandomBytes, RandomError},
    vocab,
};
use io_free_hosts::random::RandomHost;

const IO: Io<App> = Io::new();

vocab! {
    App, AppYield, AppOutput {
        Random(RandomBytes),
    }
}

/// Runs `coroutine` to its end, answering it with [`RandomHost`].
fn run<T>(coroutine: impl Future<Output = T>) -> T {
    let coroutine = pin!(coroutine);
    let mut pump = Pump::<App, _, _>::new(coroutine, ReadBufferNone::default());

    loop {
        match pump.resume() {
            PumpState::Yielded {
                request: AppYield::Random(len),
                answer,
            } => RandomHost.answer_bytes(len, answer),
            PumpState::Complete(output) => break output,
        }
    }
}

fn bytes(len: usize) -> Result<Vec<u8>, RandomError> {
    run(IO.random_bytes(len))
}

#[test]
fn the_count_asked_is_the_count_given() {
    for len in [1, 16, 255, 256, 257, 65_537] {
        assert_eq!(bytes(len).unwrap().len(), len);
    }
}

#[test]
fn two_draws_differ() {
    let first = bytes(32).unwrap();
    let second = bytes(32).unwrap();

    assert_ne!(first, second);
    assert_ne!(first, [0; 32]);
}

#[test]
fn zero_bytes_is_answered_empty() {
    assert_eq!(bytes(0).unwrap(), b"");
}

#[test]
fn a_coroutine_is_answered_by_the_host() {
    let coroutine = async {
        let nonce = IO.random_bytes(18).await?;
        let none = IO.random_bytes(0).await?;
        let other = IO.random_bytes(18).await?;
        Ok::<_, RandomError>((nonce, none, other))
    };

    let (nonce, none, other) = run(coroutine).unwrap();
    assert_eq!(nonce.len(), 18);
    assert!(none.is_empty());
    assert_ne!(nonce, other);
}
