---
cairn: log
change: hosts-know-no-proxy
landed: 2026-12-08
---

# Hosts know no proxy

The proxy moved out of the hosts to app-side composition over io-proxy's handshakes, the owner ruling the same day that a host supplies only its I/O. An application tunnels through a proxy in its own connect coroutine: `NetConnect` to the proxy, io-proxy's SOCKS5 or HTTP `CONNECT` handshake over `NetRead` and `NetWrite`, then `NetTlsUpgrade` for a TLS target.

The `proxy` module is gone (`Proxy`, `ProxyAuth`, `ProxyError`, the URL and environment parsing), with the io-proxy, url, percent-encoding and secrecy dependencies. `NetHostStd::new(tls)` and `set_profile(profile, tls)` take no proxy, and `NetConnect` always connects directly, each resolved address within the connect timeout.

Tests: 107 before, 83 after: the 24 proxy tests left with their capability (tests/proxy.rs, the environment unit tests and three of tests/net.rs).

Capabilities moved: features, net; proxy removed.
