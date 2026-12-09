#![cfg_attr(docsrs, feature(doc_cfg))]

//! # io-free-hosts
//!
//! The modules of an [io-free] application's catalogue: the code performing
//! the I/O its coroutines ask for. An application names them in its `app!`,
//! one line per slot, and runs every protocol's coroutines on the `App` it
//! generates:
//!
//! ```rust,ignore
//! io_free::app! {
//!     net: io_free_hosts::net::std;
//!     env: io_free_hosts::env::std;
//!     time: io_free_hosts::time::std;
//! }
//!
//! let mut app = App::new(&config);
//! let greeting = app.run(|io| session_open(io, &account));
//! ```
//!
//! Each module is a plain Rust module exporting `Module<'a>` and `Slot`, its
//! host implementing `io_free::app::Module` and `io_free::app::Serve` (or
//! `ServeAsync`) for what it serves: [`net`], [`env`](mod@env), [`fs`],
//! [`process`], [`time`] and [`random`], each behind its feature, the
//! blocking ones in the `std` runtime submodule; [`notify`] behind one
//! feature per D-Bus library, and `notify-rust` for macOS and Windows. An
//! application overrides one by naming its own module instead.
//!
//! `App::new(&config)` builds each module from its view of the
//! configuration: the net module from a [`net::view::NetView`] it shares
//! (`AsRef<Arc<NetView>>`), so an `App` outlives the configuration it was
//! built from, the others from nothing. Coroutines decide, hosts execute:
//! the net module answers a library's `NetConnect` through its own
//! coroutine, [`net::connect::net_connect`], which reads the profile's
//! proxy (or the environment's, through `EnvGet`), opens the streams, runs
//! the SOCKS5 or HTTP `CONNECT` handshake and upgrades to TLS through the
//! same catalogue. The host itself knows no proxy. The net module serves
//! every network request, streams and datagram sockets in one handle table.
//!
//! [`tls`] holds the TLS settings of a profile. The TLS provider is picked
//! here (`rustls-ring`, `rustls-aws` or `native-tls`), so a library on
//! io-free declares none.
//!
//! [io-free]: https://github.com/pimalaya/io-free

#[cfg(feature = "env")]
pub mod env;
#[cfg(feature = "fs")]
pub mod fs;
#[cfg(feature = "net")]
pub mod net;
#[cfg(any(
    feature = "notify-dbus",
    feature = "notify-zbus",
    all(
        feature = "notify-rust",
        any(target_os = "macos", target_os = "windows")
    )
))]
pub mod notify;
#[cfg(feature = "process")]
pub mod process;
#[cfg(feature = "random")]
pub mod random;
#[cfg(feature = "time")]
pub mod time;
#[cfg(feature = "net")]
pub mod tls;
