---
cairn: change
id: owner-review
status: landed
created: 2026-12-08
---

# Owner review of 2026-12-08

## Why

The owner reviewed the crate on 2026-12-08, after io-free landed on its master, and ruled on nine points:

1. The identity was stale: the description, the README and the lib.rs header still said "blocking stream and TLS utils" with "three modules", while the crate is now mostly the std host of io-free.
2. `stream::Stream`, `retry` and `proxy` stay public, sirup, unfog and the io-smtp tests still using them, documented as the blocking transport beside `NetHost`.
3. `NetHost` answered neither `NetTlsAccept`, which the io-smtp server asks for STARTTLS, nor the datagram requests.
4. The library returned `anyhow` errors, against crate-008 (errors written by hand).
5. The `std` feature did not mean std, the crate never being `no_std`: it brought the blocking transport, io-proxy and uds_windows. `process` pulled it for nothing.
6. src/net.rs was 1338 lines mixing the host, sockets, timeouts and TLS, with a private `NetWait` colliding by name with `io_free::net::wait::NetWait`.
7. src/proxy.rs was to be checked against io-proxy for duplicated logic.
8. The layout guard reported 36 hits.
9. 33 unit tests sat in src/, some going through the public API only.

## What

- Cargo.toml description, README opening and features, lib.rs header rewritten; every module, test and example file opens with a `//! # Title` header.
- `Stream`, `retry` and `proxy` documented as the blocking transport: `NetHost` shares the proxy and the TLS options with `Stream`, never its handle.
- `NetHost::set_tls_accept` takes a new `tls::TlsAccept` (provider, rustls crypto, certificate chain and key paths); `NetHost::tls_accept` secures a plain TCP stream as the server of the handshake, under the connect timeout, with rustls (`rustls::Connection` now holds client and server sessions) or Native TLS (its `alpn-accept` feature); without a certificate it refuses with `NetError::Failed` over an `io::Error` of kind `Unsupported`. `NetHost::answer_tls_accept` answers the request. `NetHost::adopt` takes in a TCP stream the application accepted, so a server has a handle to accept TLS on.
- `NetHost::bind` and `NetHost::send_to` answer `NetBind` and `NetSendTo` over std's `UdpSocket`, datagram sockets and streams sharing one handle counter, `close` closing either. `NetHost::answer_datagram` answers the datagram group and refuses `NetWait` (`Unsupported`): it watches several handles against a deadline on the host's clock and wakes on a notification, which std's blocking sockets cannot do without a poller.
- `anyhow` leaves the crate: `proxy::ProxyError`, `stream::StreamError` and `tls::TlsError`, written by hand with `Display` and `Error::source`, the message of a chain being each error's own after a colon.
- Features by capability: `std` is gone, `net` brings the transport, the proxy, the retry strategy, the TLS options and `NetHost`; the TLS providers imply `net`; `process` no longer pulls the transport; `tls` is gated on `net`. `url` and `secrecy` become optional under `net`. Default stays `rustls-ring`.
- src/net.rs split by concern into net/connect.rs, net/tls.rs, net/datagram.rs, net/socket.rs and net/transport.rs; the private wait renamed `NetSocketWait`. The TLS builders and the pinning verifier move from stream.rs to tls.rs and tls/pinned.rs, shared by `Stream` and `NetHost`.
- proxy.rs against io-proxy: no logic duplicated. The handshakes, the SOCKS5 address and credential checks and the HTTP target check are io-proxy's already; the module keeps URL parsing, the environment, the bypass, the TCP connect and the pump call.
- Guard at zero: headers, item order (fs.rs, time.rs, net.rs, the consts of tests/net.rs), no `super::` import.
- Tests through the public API move to tests/: proxy.rs (from_url, connect), process.rs, and the socket timeout test of net (through `NetHost::adopt`).

## Consumers

The feature rename breaks every manifest naming `pimalaya-stream/std` or `features = ["std"]`; the typed errors break code matching on `anyhow` (none found: every consumer uses `?` into its own `anyhow`, which still works). The exact edits are in the log entry.
