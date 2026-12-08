---
cairn: spec
capability: features
status: current
---

# Features

The cargo features, one per capability an application turns on: the crate is never `no_std`, so no feature is named after std.

### Requirement: Features by capability

The crate SHALL gate each host behind a feature named after it: `net` (`NetHost`, with the proxy, the TLS options, `Stream` and its retry strategy), `fs` (`FsHost`), `process` (`ProcessHost`), `time` (`TimeHost`) and `random` (`RandomHost`). A feature SHALL pull only what its host needs: `process`, `time` and `random` pull no network code. The TLS providers (`rustls-ring`, `rustls-aws`, `native-tls`) SHALL imply `net`, and `vendored` builds the Native TLS library from source when `native-tls` is on. The default SHALL be `rustls-ring`. Every combination, none included, SHALL build.

#### Scenario: A filesystem host alone
- GIVEN an application enabling `fs` with no default features
- WHEN it builds
- THEN it pulls neither io-proxy nor a TLS provider, and the crate holds `fs` alone
