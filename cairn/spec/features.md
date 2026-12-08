---
cairn: spec
capability: features
status: current
---

# Features

The cargo features run on two axes: the capabilities an application turns on, and the runtime its hosts run on.

### Requirement: Capabilities and runtimes

The crate SHALL gate each capability behind a feature named after it: `net` (the TLS and proxy settings), `fs`, `process`, `time` and `random`. The runtime feature `std` SHALL bring the blocking hosts: a host SHALL exist where a capability meets a runtime, in the runtime's submodule of the capability, named with the runtime as suffix (`net::std::NetHostStd`, `fs::std::FsHostStd`, `process::std::ProcessHostStd`, `time::std::TimeHostStd`). `random` needs no runtime: `RandomHost` SHALL exist under `random` alone. A feature SHALL pull only what its capability needs: `process`, `time` and `random` pull no network code. The TLS providers (`rustls-ring`, `rustls-aws`, `native-tls`) SHALL imply `net`, and `vendored` builds the Native TLS library from source when `native-tls` is on. The default SHALL be `std` and `rustls-ring`. Every combination, none included, SHALL build.

#### Scenario: A filesystem host alone
- GIVEN an application enabling `std` and `fs` with no default features
- WHEN it builds
- THEN it pulls neither io-proxy nor a TLS provider, and the crate holds `fs::std::FsHostStd` alone

#### Scenario: Settings without a host
- GIVEN a crate enabling `net` alone
- WHEN it builds
- THEN it holds the TLS and proxy settings, and no host
