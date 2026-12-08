# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

First release under the name io-free-hosts. Up to 0.4.1 this crate was [pimalaya-stream](https://github.com/pimalaya/stream), whose CHANGELOG holds the earlier history; pimalaya-stream stays frozen at 0.4.x on crates.io. The changes below are against the unreleased state of pimalaya-stream's `coroutine-v2` branch.

### Added

- Added the `std` runtime feature. A host exists where a capability feature (`net`, `fs`, `process`, `time`) meets a runtime, under the runtime's submodule; `random` needs no runtime. The default is `std` and `rustls-ring`.

### Changed

- Renamed the crate to `io-free-hosts` (lib `io_free_hosts`), starting again at 0.1.0.
- Moved the hosts into their runtime submodule with a runtime suffix: `net::std::NetHostStd`, `fs::std::FsHostStd`, `process::std::ProcessHostStd`, `time::std::TimeHostStd`. `random::RandomHost` keeps its name.
- Renamed `NetHost::adopt` to `NetHostStd::attach`.
- Moved `TlsError` to `tls::error`.
- **BREAKING**: `NetHostStd::new(tls)` and `NetHostStd::set_profile(profile, tls)` take no proxy: `NetConnect` always connects directly.

### Removed

- **BREAKING**: Removed the `proxy` module (`Proxy`, `ProxyAuth`, `ProxyError`, the URL and environment parsing) and the io-proxy dependency. A host knows no proxy: an application tunnels through one by composing io-proxy's handshakes in its own connect coroutine (`NetConnect` to the proxy, the handshake, then `NetTlsUpgrade`).
- Removed the blocking transport `stream::Stream`, its options and the `retry` module: they stay in pimalaya-stream 0.4.x.
- Removed the per-request public methods of the filesystem host (`file_read`, `dir_create`, ...) and `RandomHost::bytes`: requests go through `FsHostStd::answer` and `RandomHost::answer_bytes`.
- Removed `Rustls::alpn`: each handshake offers the ALPN list its request names.
- Removed `TlsError::ServerName` and `TlsError::HandshakeWouldBlock`, built by `Stream` only.
