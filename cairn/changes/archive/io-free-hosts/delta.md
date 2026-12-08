---
cairn: delta
change: io-free-hosts
---

# Delta

## ADDED Requirements

In cairn/spec/features.md, "Capabilities and runtimes": the `std` runtime feature, hosts where a capability meets a runtime, `RandomHost` under `random` alone, default `std` and `rustls-ring`.

## MODIFIED Requirements

- net, fs, process, time, random: the hosts are `NetHostStd`, `FsHostStd`, `ProcessHostStd`, `TimeHostStd` under their capability and `std`; `NetHostStd::attach` replaces `adopt`; `FsHostStd` answers through `answer` only; `RandomHost` through `answer_bytes`.
- tls: the settings hold no ALPN list; `TlsError` lives in `tls::error`, without `ServerName` and `HandshakeWouldBlock`.
- proxy: `ProxyError` lives in `proxy::error`; `Proxy::connect` is the `std` runtime's.

## REMOVED Requirements

- cairn/spec/connect.md (the blocking `Stream`) and cairn/spec/retry.md (its retry strategy), whole.
