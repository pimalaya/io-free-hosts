---
cairn: spec
capability: features
status: current
---

# Features

The cargo features run on two axes: the capabilities an application turns on, and the runtime its hosts run on.

### Requirement: Capabilities and runtimes

The crate SHALL gate each capability behind a feature named after it: `net` (the view, the proxies and the route decision, pulling io-socks, io-http with its `connect` feature alone, so no url crate, and secrecy), `env`, `fs`, `process`, `time` and `random`. The runtime feature `std` SHALL bring the blocking modules: a module SHALL exist where a capability meets a runtime, in the runtime's submodule of the capability, its host named with the runtime as suffix (`net::std::NetHostStd`, `env::std::EnvHostStd`, `fs::std::FsHostStd`, `process::std::ProcessHostStd`, `time::std::TimeHostStd`). `random` needs no runtime: `RandomHost` SHALL exist under `random` alone. The notify modules SHALL each sit behind the feature of their D-Bus library, `notify-dbus` (libdbus) and `notify-zbus` (zbus, blocking and asynchronous), with no `std` to ask; `notify-rust` SHALL pull notify-rust on macOS and Windows only, building and adding nothing elsewhere. A feature SHALL pull only what its capability needs: `env`, `process`, `time` and `random` pull no network code. The TLS providers (`rustls-ring`, `rustls-aws`, `native-tls`) SHALL imply `net`, and `vendored` builds the Native TLS library and libdbus from source when `native-tls` or `notify-dbus` is on. The default SHALL be `std`, `env` and `rustls-ring`, the net module asking an env module beside it. Every combination, none included, SHALL build.

#### Scenario: A filesystem host alone
- GIVEN an application enabling `std` and `fs` with no default features
- WHEN it builds
- THEN it pulls no TLS provider, and the crate holds `fs::std::FsHostStd` alone

#### Scenario: Settings without a host
- GIVEN a crate enabling `net` alone
- WHEN it builds
- THEN it holds the TLS settings, the view, the proxies and the route decision, and no host
