---
cairn: log
change: io-free-hosts
landed: 2026-12-08
---

# io-free-hosts

The crate was pimalaya-stream up to 0.4.1. On 2026-12-08 the owner archived pimalaya/stream read-only and carried the code on in pimalaya/io-free-hosts, its history kept: the crate is now io-free-hosts 0.1.0, "Hosts for io-free coroutines". pimalaya-stream stays frozen at 0.4.x on crates.io and in the archived repository, with its blocking `Stream` and `retry` for the clients not on io-free yet (sirup, unfog, io-smtp's tests/common.rs).

The features run on two axes: the capabilities `net`, `fs`, `process`, `time`, `random`, and the runtime `std`, the default being `std` and `rustls-ring`. Hosts live in their runtime submodule, suffixed: `net::std::NetHostStd`, `fs::std::FsHostStd`, `process::std::ProcessHostStd`, `time::std::TimeHostStd`; `random::RandomHost` needs no runtime. The settings of a host stay with it until a second runtime shares them; the TLS and proxy settings, the proxy URL parsing and the environment resolution sit in the parent modules.

`FsHostStd` answers through `answer` only, beside `hold` and `release`, and `RandomHost` through `answer_bytes`; their tests go through those. `NetHostStd::attach` replaces `adopt`. `Rustls::alpn`, which no host read, and the `TlsError` variants only `Stream` built are gone. `TlsError` and `ProxyError` moved to `tls::error` and `proxy::error`; the latter keeps `proxy.rs` free of the `std` and `url` imports the family layout guard takes for its own submodules. tls/rustls.rs folds in the pinned verifier, tls/native_tls.rs holds the native-tls builders, and proxy splits into url, env and std.

Consumers, at their re-pin: the dependency `pimalaya-stream = { ..., features = ["std" or "net", ...] }` becomes `io-free-hosts = { ..., features = ["std", "net", ...] }` (adding `std` wherever a host is used), the git pin `pimalaya/stream` becomes `pimalaya/io-free-hosts` on `master`; imports `pimalaya_stream::net::NetHost` become `io_free_hosts::net::std::NetHostStd` (likewise `fs`, `process`, `time`), `proxy::ProxyError` becomes `proxy::error::ProxyError`, `tls::TlsError` becomes `tls::error::TlsError`; direct calls of `FsHost::file_read` and the like, and of `RandomHost::bytes`, go through a coroutine; `tls.rustls.alpn` moves into the application's own settings.

Tests: 107 passed (111 before, the 4 of tests/retry.rs gone).

Capabilities moved: features, net, fs, process, time, random, tls, proxy; connect and retry removed.
