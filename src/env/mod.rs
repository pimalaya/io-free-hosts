//! # Env
//!
//! The env modules of an application's catalogue, answering io-free's
//! `EnvGet`. The blocking one is [`std`](mod@std).

#[cfg(feature = "std")]
pub mod std;
