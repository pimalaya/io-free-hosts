---
cairn: delta
change: owner-review
---

# Delta

## ADDED Requirements

- net: "TLS accepted as the server" (`set_tls_accept`, `tls_accept`, no certificate refused as `Unsupported`), "Streams the application opened" (`adopt`, with the socket timeout scenario moved from a unit test), "Datagram sockets" (`bind`, `send_to`, `close`), "No wait" (`NetWait` refused as `Unsupported`).
- tls: "Server certificate" (`TlsAccept`, one rustls server configuration per ALPN list) and "Errors" (`TlsError`).
- connect: "Errors" (`StreamError`).
- proxy: "Errors" (`ProxyError`, a message being its own and its sources' after a colon).
- features (new capability, cairn/spec/features.md): "Features by capability".

## MODIFIED Requirements

- net, "io-free network answers": the methods are `connect`, `tls_upgrade`, `tls_accept`, `read`, `write`, `close`, `bind` and `send_to`; handles count streams and datagram sockets together; `close` drops either.
- net, "One answer per network request": `answer_tls_accept` answers `NetTlsAccept` and `answer_datagram` the datagram group, beside `answer`.
- net, "Connect and write deadlines": the connect timeout bounds the handshake of `tls_accept` too.

## REMOVED Requirements
