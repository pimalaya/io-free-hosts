---
cairn: delta
change: hosts-know-no-proxy
---

# Delta

## ADDED Requirements

## MODIFIED Requirements

In cairn/spec/features.md, "Capabilities and runtimes": `net` gates the TLS settings only, and its scenarios no longer mention io-proxy or proxy settings.

In cairn/spec/net.md, "io-free network answers": `connect` opens TCP directly. "Network settings per profile": a profile holds one TLS configuration, no proxy. "Connect and write deadlines" and "Socket timeouts set only when they change": no proxy connect or handshake to bound.

## REMOVED Requirements

cairn/spec/proxy.md: the whole proxy capability (URL and environment parsing, `no_proxy`, the SOCKS5 and HTTP `CONNECT` tunnels, the proxy errors). A host knows no proxy; an application composes io-proxy's handshakes in its own connect coroutine.
