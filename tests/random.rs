//! # Random
//!
//! `RandomHost` as the random module of a catalogue: exactly the bytes
//! asked, drawn from the operating system's secure source.

#![cfg(feature = "random")]

use io_free::{app, io::Io, random::RandomError, run::Run};

const IO: Io<AppVocab> = Io::new();

app! {
    random: io_free_hosts::random;
}

/// Runs `coroutine` to its end on a catalogue holding [`RandomHost`].
///
/// [`RandomHost`]: io_free_hosts::random::RandomHost
fn run<T>(coroutine: impl Future<Output = T>) -> T {
    App::new(&()).run(|_| coroutine)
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

/// The same host named in an `app_async!` catalogue.
mod asynchronous {
    use io_free::{app_async, random::RandomError, run::RunAsync};

    app_async! {
        random: io_free_hosts::random;
    }

    #[test]
    fn an_async_coroutine_is_answered_by_the_host() {
        let mut app = App::new(&());
        let drawn = app.run(|io| async move {
            let nonce = io.random_bytes(18).await?;
            let none = io.random_bytes(0).await?;
            Ok::<_, RandomError>((nonce, none))
        });

        let (nonce, none) = async_io::block_on(drawn).unwrap();
        assert_eq!(nonce.len(), 18);
        assert!(none.is_empty());
    }
}
