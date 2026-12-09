---
cairn: log
change: the-net-module
landed: 2026-12-09
---

# The net module

io-free-hosts provides the modules of io-free's app catalogue (io-free cairn/changes/the-app-catalogue, phase 3). Every host implements io-free's `Serve` for what it serves and sits in a plain Rust module in the slot form, exporting `Module<'a>` and `Slot`: `net::std`, `env::std` (new), `fs::std`, `process::std`, `time::std`, `random`, `notify::dbus` and `notify::zbus` (new). The per-host `answer` methods are gone.

`NetHostStd<'a>` is built from a `NetView` only: profiles keyed by `NetProfile`, each with its TLS and its proxy, the connect, read and write timeouts, and the server certificate. `new(tls)`, `Default`, `set_profile`, the three timeout setters and `set_tls_accept` are gone, so a forgotten proxy can no longer connect directly and silently. Rustls configurations live as long as the host.

The net module answers every `NetConnect` through its front, `net::connect::net_connect`, run on the same `App`: direct, SOCKS5 through io-socks (the proxy opened with `NetOpen`, the handshake, then `NetTlsUpgrade` to the target with its ALPN), or the environment's proxy read through `EnvGet` (`no_proxy`, `NO_PROXY`, then `all_proxy`, `ALL_PROXY`), the bypass being the pure `net_proxy_bypass`. Any handshake failure closes the proxy stream. The URL parsing and the bypass come back from ccb8bfb src/proxy/, written without the url crate so the net module pulls no IDNA tables; `https_proxy` is no longer read. HTTP `CONNECT` waits for io-http's adaptation: `NetProxy::Http` fails with `NetProxyError::HttpUnsupported`, and the change stays active for it.

`tls_upgrade` now verifies the name its request asks, whatever the stream connected to, as io-free's requests spec says (io-free family-migration question 16): a tunnel's stream connected to the proxy and verifies the target. A stream naming no host (attached) is still refused.

Notify: `notify::dbus` calls the Notifications interface through the dbus crate (libdbus, `vendored` builds it), `notify::zbus` through zbus for `app!` and `app_async!` alike; both answer `Unavailable` when no bus or no service answers. notify-rust was not used: its error exposes no kind and no source, so `Unavailable` could not be told from a failure, and its two D-Bus backends switch on an environment variable once features unify. The dev shell gains libdbus.

Tests: 83 before (on the io-free rev of the lockfile; the old tree no longer builds against io-free master), 110 after with all features, plus 4 live tests ignored by default. New: tests/connect.rs (the decision on a scripted catalogue), tests/module.rs (`net::std` on loopback sockets through an in-process SOCKS5 proxy, the system proxy through an overridden env module, a TLS profile past the tunnel), tests/env.rs, tests/notify.rs (each module without a session bus, in a child process), tests/proxy.rs with tests/proxy.sh (3proxy in Docker: 4 passed on 2026-12-09). The test of a read deadline removed mid-life went with its setter, and the refusal of an upgrade naming another host became a test of the name verified.

Capabilities moved: features, net, tls, fs, process, time, random; proxy, env and notify added.
