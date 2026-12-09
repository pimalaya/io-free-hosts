---
cairn: log
change: the-net-module
landed: 2026-12-09
---

# HTTP CONNECT and one net module

The last two items of the-net-module, which is archived with this entry.

## HTTP CONNECT

`NetProxy::Http` now tunnels: `net_connect` opens the proxy with `NetOpen`, runs io-http's `http11_connect` (io-http coroutine-v2 bd9d5ce, its `connect` feature alone, so the url crate and its IDNA tables stay out of the net module) with the profile's credentials as `HttpAuthBasic`, then upgrades an implicit TLS endpoint with `NetTlsUpgrade` to the target, closing the proxy stream on any failure, as SOCKS5 does. A timeout or an interruption of the host comes back as it was; any other handshake failure is `NetProxyError::HttpHandshake { host, port, source: Http11ConnectError }`, a non-`2xx` status included (`Refused(407)` for wrong credentials). A username Basic cannot carry, possible only in a view built by hand since `from_url` already refuses it, fails with `NetProxyError::HttpCredentials` before the proxy is opened. `NetProxyError::HttpUnsupported` is gone. The upgrade after the tunnel keeps io-free's refusal of plaintext unread bytes, so a proxy appending bytes before the target's TLS fails the upgrade rather than smuggling them in.

io-free-hosts depends on io-http with `default-features = false, features = ["connect"]`, pinned in `[patch.crates-io]` on io-http's `coroutine-v2` branch like the family pins; Cargo.lock records io-free and io-http as path entries from the local build until the lead relocks on the pushed revisions.

## The system's proxy and `https_proxy`

`System` now reads `https_proxy`, `HTTPS_PROXY` before `all_proxy`, `ALL_PROXY`, but only for an HTTPS target. The conventional precedence (curl, and Go and Python for the scheme variables) reads the target scheme's variable first and `all_proxy` as the fallback, and never applies `https_proxy` to a protocol it does not name: curl sends IMAP through `imap_proxy` or `all_proxy`, never `https_proxy`. The old crate read `all_proxy`, `ALL_PROXY`, `https_proxy`, `HTTPS_PROXY` for every connection: the scheme variable after `all_proxy`, and an HTTPS proxy applied to IMAP and SMTP, whose ports a Squid with its default `SSL_ports` (443 alone) refuses to `CONNECT` to. `NetConnect` carries no scheme, so the decision takes the one sign of HTTP a connection carries: an implicit TLS endpoint whose ALPN offers `http/1.0`, `http/1.1` or `h2`. A plain TCP endpoint carries none, so `http_proxy` is not read. Today io-http's callers offer no ALPN, so the `https_proxy` path waits for them to offer `http/1.1` on their TLS endpoints (a follow-up for io-http's users, not taken here); until then HTTPS goes through `all_proxy` as before, never silently through a proxy it was not asked to use.

## One net module

Following io-free's one net slot of the same day, `NetHostStd`'s `Serve<Net, V>` serves the whole group: streams, `NetTlsAccept` (from the view's server certificate), `NetBind`, `NetSendTo` and `NetWait` (still refused as `Unsupported`, std's blocking sockets having no poller), one handle table for streams and sockets. The separate `Serve<Datagram, V>` and `Serve<NetTlsAccept, V>` are gone; the datagram code stays in net/std/datagram.rs as `bind` and `send_to`. A catalogue naming `net::std` now serves datagram sockets and server TLS with no hand-written pump.

## Tests

110 before, 121 after with all features, plus 8 live tests ignored by default (4 before) and 2 ignored doctests. tests/connect.rs: the HTTP-unsupported test replaced by 8 (a tunnel with the greeting in the proxy's read, Basic credentials, an implicit TLS endpoint upgraded past the tunnel, a 407 closing the proxy stream, a colon username failing before anything is opened, an HTTPS target reading `https_proxy` first, falling back to `all_proxy`, and an IMAP target, plain or TLS, never reading `https_proxy`). tests/module.rs: an in-process HTTP proxy, a profile with credentials tunnelling to a name only the proxy resolves, and a TLS profile secured past the HTTP tunnel. tests/datagram.rs: the wait refused through an `app!` catalogue, and sockets numbered and closed with streams by the one module. tests/net.rs: a server coroutine on a catalogue accepting TLS through the net module. tests/proxy.sh adds 3proxy's `proxy` service on 13128 (no auth) and 13129 (`test`/`secret`); tests/proxy.rs adds four HTTP tests (no auth, credentials, wrong credentials as 407, `ALL_PROXY=http://...`): 8 live passed on 2026-12-09.

Capabilities moved: proxy (an HTTP CONNECT tunnel added, replacing "HTTP CONNECT not supported yet"; the system's proxy reads `https_proxy` for HTTPS targets), net (one answer per network request, no wait, the module's bound), features (`net` pulls io-http).
