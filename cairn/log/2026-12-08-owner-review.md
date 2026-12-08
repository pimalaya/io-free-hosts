---
cairn: log
change: owner-review
landed: 2026-12-08
---

# Owner review of 2026-12-08

The owner reviewed the crate on 2026-12-08 and ruled on nine points, all landed here.

**Identity.** The Cargo.toml description, the README opening and features and the lib.rs header now say what the crate is: the standard, blocking host of io-free coroutines, one host per feature, plus the blocking transport. Every module, test and example file opens with a `//! # Title` header.

**The blocking transport stays public.** `stream::Stream`, `retry` and `proxy` keep their API. `NetHost` shares the proxy and the TLS options and builders with `Stream`, never its handle. Were `Stream` and `retry` to go internal, these would move first: sirup's session (src/session.rs, `Stream`, `Retry` and `set_nonblocking` for its proxy loop), unfog's CalDAV well-known lookup (src/caldav/client.rs, `Stream::connect_tls`), the io-smtp tests (tests/common.rs, `Stream::connect_tcp` and `connect_tls`), and this crate's three examples. `proxy` cannot go internal: 22 family files name `proxy::Proxy` in their configuration.

**TLS accepted as the server.** `NetHost::set_tls_accept` takes a new `tls::TlsAccept` (provider, rustls crypto, certificate chain and key paths), and `NetHost::tls_accept` secures a plain TCP stream as the server of the handshake, under the connect timeout, accepting the ALPN list its request names. Under rustls the stream's session is now a `rustls::Connection`, client or server, and the server configurations are kept per ALPN list as the client ones are; under Native TLS the acceptor takes its `alpn-accept` feature, turned on by `net`. Without a certificate the accept fails as `NetError::Failed` over an `io::Error` of kind `Unsupported`, the stream left plain. `NetHost::answer_tls_accept` answers the request, out of io-free's network group. `NetHost::adopt` takes in a TCP stream the application accepted, the timeouts its socket carries kept as the host's starting point, so a server has a handle to accept TLS on. The ruling named `tls::TlsServer` for the server's configuration, but that type is what a client trusts in the server; a new type was needed.

**Datagram sockets.** `NetHost::bind` and `NetHost::send_to` answer `NetBind` and `NetSendTo` over std's `UdpSocket`, datagram sockets and streams sharing one handle counter, `close` dropping either. `NetHost::answer_datagram` answers the datagram group and refuses `NetWait` as `Unsupported`: a wait watches up to four handles against a deadline on the host's clock (`TimeNow`, which `NetHost` does not hold) and wakes on a notification of the application, which std's blocking sockets cannot do without a poller (no `poll` in std, and neither libc nor mio is a dependency). A single-handle wait over a socket read timeout would answer only part of the request, so none is answered.

**No anyhow.** `proxy::ProxyError`, `stream::StreamError` and `tls::TlsError` are written by hand, `Display` and `Error::source`, one variant per cause. A message the spec quotes is the error's own followed by its sources', each after a colon, which is what `anyhow`'s alternate format printed: the spec scenarios keep their text. `NetHost` puts them whole in `NetError::Failed`; a proxy timeout is still told by walking the source chain for an `io::Error` of kind `TimedOut` or `WouldBlock`.

**Features by capability.** `std` is gone. `net` brings what it gated (the transport, io-proxy, percent-encoding, uds_windows) with io-free, `NetHost`, and `url` and `secrecy`, now optional. The TLS providers imply `net`; `process` pulls only io-free; `tls` is gated on `net`. The default stays `rustls-ring`. tests/retry.rs is gated on `net`, so each feature alone now runs its own tests (the open item of 2026-12-07).

**net.rs by concern.** src/net.rs (1338 lines) holds the host, its settings and its read, write, close and answer; src/net/connect.rs the connect and `adopt`; src/net/tls.rs the upgrade, the accept and their providers; src/net/datagram.rs the UDP sockets; src/net/socket.rs the kernel socket, its timeouts and the retry loop, the private `NetWait` renamed `NetSocketWait` so it no longer shadows `io_free::net::wait::NetWait`; src/net/transport.rs the plain or secured stream. The TLS builders and the pinning verifier move from stream.rs to tls.rs and src/tls/pinned.rs, `Stream` and `NetHost` both using them.

**proxy.rs and io-proxy.** Nothing is duplicated: the handshakes, the SOCKS5 address and credential checks and the HTTP target check are io-proxy's already, and proxy.rs calls them. It keeps the URL parsing, the environment, the `no_proxy` bypass, the TCP connect under a timeout and the call to io-proxy's pump. Nothing moved.

**Guard at zero** (36 hits before): headers, `impl FsHost` right under its type, `Default` after the inherent impls of `NetHost` and `TimeHost`, the consts of tests/net.rs under its imports, no `super::` import.

**Tests.** Through the public API, to tests/: tests/proxy.rs (the `from_url` and `connect` tests), tests/process.rs (gated on Unix, running /bin/sh), and the socket timeout test of net, now through `NetHost::adopt`. New: tests/datagram.rs (4) and, in tests/net.rs, a rustls and a Native TLS accept, an accept without a certificate. Kept in src/, each needing a private item: the four retry tests of src/net/socket.rs (the private `NetSocketWait::retry`), the restore test of src/net.rs (the private `NetTransport::restored`), the TLS-read write test of src/net.rs (a hand-built rustls session injected as a stream), the rustls configuration sharing of src/net/tls.rs (the private settings), the `from_vars` and bypass tests of src/proxy.rs (private, the environment injected), and the dangling-link test of src/fs.rs (the private `entry_kind`). 104 tests before, 111 after (16 in src/, 95 in tests/).

Gates: tests under all features (111 passed), each feature alone (`net` 36, `fs` 24, `process` 3, `time` 6, `random` 4, `rustls-ring` 71, `rustls-aws` 36, `native-tls` with `vendored` 36; `native-tls` without `vendored` fails to load libssl.so.3 in the devshell, as before), clippy with warnings denied on all features and on each alone, `cargo doc` with warnings denied, `-D missing_docs`, the guard, cairn verify. io-proxy was taken from its local tree, its pushed `coroutine-v2` not building against io-free master yet.

io-smtp, built on a copy against this tree (its own left untouched): 424 passed, its gmail and outlook suites left out, their dev-dependency io-oauth 0.7.0 from crates.io asking `pimalaya-stream/std`. That is the trap of this rename: every published crate asking `std` (io-oauth 0.7.0 at least) refuses a 0.4 stream without it, so the crate must move to 0.5.0 before a consumer pins it, the version left to the owner.

Consumer edits, none made here:

- `pimalaya-stream/std` becomes `pimalaya-stream/net` in the `connect` feature of io-imap, io-smtp, io-managesieve, io-gcal, io-gtasks, io-gpeople and io-pim-discovery (their `std` feature already names `net`).
- `features = ["std"]` becomes `features = ["net"]` on the pimalaya-stream dependency of himalaya, calendula, cardamum, carillon, ortie, sirup and unfog (journal and linux-old are on 0.3).
- Code: none found matching on `anyhow` errors from this crate; `?` into an application's own `anyhow` still works. The io-smtp server can answer its `TlsAccept` entry with `NetHost::answer_tls_accept` once a host adopts the accepted socket.

Capabilities moved: net (TLS accept, adopt, datagram, no wait), tls (server certificate, errors), connect (errors), proxy (errors), features (new).
