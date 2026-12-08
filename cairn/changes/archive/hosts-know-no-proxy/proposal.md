---
cairn: change
id: hosts-know-no-proxy
status: landed
created: 2026-12-08
---

# Hosts know no proxy

## Why

The owner ruled on 2026-12-08 that a host supplies only its I/O. `NetHostStd` ran io-proxy's handshakes itself, through io-proxy's std pump, while answering `NetConnect`: a protocol executed inside a host instead of composed as a coroutine. That kept the handshakes away from any other runtime and from in-memory tests, and made the hosts depend on a protocol crate.

## What

- The `proxy` module goes: `Proxy`, `ProxyAuth`, `ProxyError`, the URL and environment parsing, and the blocking connect through a proxy. io-proxy, url, percent-encoding and secrecy leave the dependencies.
- `NetHostStd::new(tls)` and `set_profile(profile, tls)` take no proxy, and a profile holds only its TLS.
- `NetConnect` always connects directly: the name resolved, each address connected within the connect timeout, an IPv6 literal taken with or without brackets.
- An application tunnels through a proxy in its own connect coroutine: `NetConnect` to the proxy, io-proxy's handshake over `NetRead` and `NetWrite`, then `NetTlsUpgrade` for a TLS target.

Consumers: every application and io-* std client passing a `Proxy` to the host moves it to its own connect coroutine (the family's proxy composition is planned in pimalaya-config).
