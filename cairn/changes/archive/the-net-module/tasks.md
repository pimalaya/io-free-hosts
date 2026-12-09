---
cairn: tasks
change: the-net-module
---

# Tasks

Driven by io-free's the-app-catalogue, phase 3, after its spike and its phase 2.

- [x] delta.md from the spike's shapes
- [x] `Serve` for every host, modules in the slot form (`Module<'a>`, `Slot`), `host!` having been superseded: `net::std`, `env::std`, `fs::std`, `process::std`, `time::std`, `random`, `notify::dbus`, `notify::zbus`
- [x] `NetHostStd` built from the net module's view, no constructor argument or setter left
- [x] The net decision coroutine: direct, SOCKS5 (io-socks), `System` through `EnvGet`, `no_proxy` as a pure function, then `NetTlsUpgrade` to the target; the proxy stream closed on any handshake failure
- [x] HTTP `CONNECT` through io-http's handshake (`http11_connect`, io-http's `connect` feature, no url crate); `System` reads `https_proxy` for HTTPS targets
- [x] `NetHostStd` serves io-free's whole `Net` group as one module (datagram sockets and `NetTlsAccept` included), the separate `Serve<Datagram>` and `Serve<NetTlsAccept>` gone
- [x] The view type: profiles with TLS, proxy, credentials as `SecretString`; connect, read and write timeouts; the server certificate
- [x] `env::std`, `notify::dbus` (libdbus, `vendored`) and `notify::zbus` (blocking and asynchronous); Android supplies its own module
- [x] Live proxy tests against a Docker SOCKS5 proxy, through `app!` (tests/proxy.sh, tests/proxy.rs)
- [x] Live proxy tests against a Docker HTTP proxy, with HTTP `CONNECT`
- [x] Fold into spec, log, CHANGELOG
- [x] Archive, once HTTP `CONNECT` is wired
