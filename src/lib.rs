#![cfg_attr(docsrs, feature(doc_cfg))]

//! # io-free-hosts
//!
//! Hosts for [io-free] coroutines: the code that performs the I/O a
//! coroutine asks for. One module per capability, each behind its feature:
//! [`net`], [`fs`], [`process`], [`time`] and [`random`]. A host lives in
//! the runtime submodule of its capability ([`net::std::NetHostStd`]), the
//! `std` feature bringing the blocking ones.
//!
//! [`tls`] and [`proxy`] hold the network settings an application fills
//! in. The TLS provider is picked here (`rustls-ring`, `rustls-aws` or
//! `native-tls`), so a library on io-free declares none.
//!
//! [io-free]: https://github.com/pimalaya/io-free

#[cfg(feature = "fs")]
pub mod fs;
#[cfg(feature = "net")]
pub mod net;
#[cfg(feature = "process")]
pub mod process;
#[cfg(feature = "net")]
pub mod proxy;
#[cfg(feature = "random")]
pub mod random;
#[cfg(feature = "time")]
pub mod time;
#[cfg(feature = "net")]
pub mod tls;
