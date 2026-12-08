#![cfg_attr(docsrs, feature(doc_cfg))]

//! # pimalaya-stream
//!
//! The standard, blocking host of [io-free] coroutines. A library built on
//! io-free never touches the system: its coroutines ask for I/O and the
//! application answers. This crate holds those answers for a std
//! application, one host per concern, each behind its own cargo feature:
//!
//! - [`net`] (`net`): [`net::NetHost`] connects TCP and Unix-domain
//!   streams, through a proxy when asked, secures them with TLS as a client
//!   or a server, reads, writes and binds datagram sockets.
//! - [`fs`] (`fs`): [`fs::FsHost`] answers the filesystem requests with
//!   std::fs.
//! - [`process`] (`process`): [`process::ProcessHost`] runs programs.
//! - [`time`] (`time`): [`time::TimeHost`] answers the clock and the
//!   sleeps.
//! - [`random`] (`random`): [`random::RandomHost`] draws random bytes from
//!   the operating system.
//!
//! The `net` feature also brings the blocking transport `NetHost` shares its
//! settings with: [`tls`], the provider-agnostic TLS options, [`proxy`], the
//! proxy every connection goes through, and [`stream::Stream`] with its
//! [`retry`] strategy, a `Read + Write` handle for a client not on io-free.
//! The TLS provider is picked here (`rustls-ring`, the default,
//! `rustls-aws` or `native-tls`), so a library on io-free declares none.
//!
//! The crate stays on 0.x: breaking changes land in minor bumps, each one
//! spelled out in the
//! [CHANGELOG](https://github.com/pimalaya/stream/blob/master/CHANGELOG.md).
//! What it does, capability by capability, is written down under
//! cairn/spec.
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
#[cfg(feature = "net")]
pub mod retry;
#[cfg(feature = "net")]
pub mod stream;
#[cfg(feature = "time")]
pub mod time;
#[cfg(feature = "net")]
pub mod tls;
