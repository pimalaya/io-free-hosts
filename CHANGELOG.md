# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

First release under the name io-free-hosts. Up to 0.4.1 this crate was [pimalaya-stream](https://github.com/pimalaya/stream), whose CHANGELOG holds the earlier history; pimalaya-stream stays frozen at 0.4.x on crates.io. The changes below are against the unreleased state of pimalaya-stream's `coroutine-v2` branch.

### Added

- Added the `std` runtime feature. A module exists where a capability feature (`net`, `env`, `fs`, `process`, `time`) meets a runtime, under the runtime's submodule; `random` needs no runtime. The default is `std`, `env` and `rustls-ring`.
- Added the catalogue modules of io-free's `app!`: each host implements io-free's `Module` and `Serve` for what it serves, and its Rust module exports `Module<'a>` and `Slot` (`net::std`, `env::std`, `fs::std`, `process::std`, `time::std`, `random`, `notify::dbus`, `notify::zbus`, `notify::rust`).
- Added `net::view::NetView`, the network settings a net module is built from: profiles keyed by `NetProfile` with their TLS and proxy, the connect, read and write timeouts, and the server certificate.
- Added per-profile deadlines: `NetProfileView::connect_timeout`, `read_timeout` and `write_timeout` replace the view's for the streams of that profile, `None` (the default) taking the view's.
- Added `net::connect::net_connect`, the coroutine the net module answers `NetConnect` with: direct, through a SOCKS5 proxy (io-socks) or an HTTP `CONNECT` proxy (io-http, Basic credentials) then TLS to the target, or through the environment's proxy read with `EnvGet` (`no_proxy`, `NO_PROXY`, then `https_proxy`, `HTTPS_PROXY` for an HTTPS target, one whose ALPN offers `http/1.0`, `http/1.1` or `h2`, then `all_proxy`, `ALL_PROXY`).
- Added `net::proxy`: `NetProxy` (`None`, `Socks5`, `Http`, `System` by default) with its URL parsing, credentials as `SecretString`, `net_proxy_bypass` and `NetProxyError` (`HttpCredentials` and `HttpHandshake` for HTTP tunnels).
- Added the io-http dependency under `net`, with its `connect` feature alone (no url crate).
- Added io-free's whole `Net` group to `net::std`, served as one module: streams, `NetTlsAccept` from the view's server certificate, datagram sockets in the same handle table, and `NetWait` refused.
- Added the `env` feature and `env::std::EnvHostStd`, reading the process's environment.
- Added the `notify-dbus` (libdbus, built from source with `vendored`) and `notify-zbus` (blocking and asynchronous) features and their notify modules, answering `NotifySendError::Unavailable` when no notification service answers.
- Added the `notify-rust` feature and `notify::rust`, the blocking notify module over notify-rust for the native notification centres of macOS and Windows, built on those platforms only; every notify-rust error is `NotifySendError::Failed`.

### Changed

- Renamed the crate to `io-free-hosts` (lib `io_free_hosts`), starting again at 0.1.0.
- Moved the hosts into their runtime submodule with a runtime suffix: `net::std::NetHostStd`, `fs::std::FsHostStd`, `process::std::ProcessHostStd`, `time::std::TimeHostStd`. `random::RandomHost` keeps its name.
- Renamed `NetHost::adopt` to `NetHostStd::attach`.
- Moved `TlsError` to `tls::error`.
- **BREAKING**: `NetHostStd<'a>` is built from a `NetView` only (`NetHostStd::new(&view)`); the host still knows no proxy, the net module's front deciding the route.
- **BREAKING**: `NetHostStd::tls_upgrade` verifies the name its request asks, whatever the stream connected to, so a tunnel verifies its target; a stream naming no host is still refused.
- Rustls configurations are kept for the host's life.

### Removed

- **BREAKING**: Removed the `proxy` module of pimalaya-stream (`Proxy`, `ProxyAuth`, `ProxyError`) and the io-proxy dependency: the proxy decision is the net module's coroutine, `https_proxy` is read for HTTPS targets only, and the url crate is no longer needed.
- **BREAKING**: Removed `NetHostStd`'s `Default`, `set_profile`, `set_connect_timeout`, `set_write_timeout`, `set_read_timeout` and `set_tls_accept`: their settings come from the view.
- **BREAKING**: Removed `NetHostStd::answer`, `answer_tls_accept` and `answer_datagram`, `FsHostStd::answer`, `TimeHostStd::answer_now` and `answer_sleep`, and `RandomHost::answer_bytes`: each host implements io-free's `Serve`, `NetHostStd` for the `Net` group alone (no `Serve<Datagram>` nor `Serve<NetTlsAccept>`, io-free having folded both into the group).
- Removed the blocking transport `stream::Stream`, its options and the `retry` module: they stay in pimalaya-stream 0.4.x.
- Removed the per-request public methods of the filesystem host (`file_read`, `dir_create`, ...) and `RandomHost::bytes`: requests go through `Serve`.
- Removed `Rustls::alpn`: each handshake offers the ALPN list its request names.
- Removed `TlsError::ServerName` and `TlsError::HandshakeWouldBlock`, built by `Stream` only.
