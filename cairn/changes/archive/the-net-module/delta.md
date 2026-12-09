---
cairn: delta
change: the-net-module
---

# Delta

## ADDED Requirements

- net: "The net module of a catalogue" (`net::std` exports `Module<'a>` and `Slot`, `NetHostStd::new(&NetView)` the only constructor, `NetView: AsRef<NetView>`), "A connection decided by the front" (`Serve<Net, V>`, every `NetConnect` answered by `net_connect` run as the front, refused if served plainly, `NetOpen` opening the endpoint itself).
- proxy (new capability, cairn/spec/proxy.md): "The route decided by a coroutine", "Tunnels only", "A SOCKS5 tunnel", "An HTTP CONNECT tunnel" (io-http's `http11_connect`, Basic credentials, `NetProxyError::HttpCredentials` and `HttpHandshake`), "The system's proxy" (`https_proxy`, `HTTPS_PROXY` before `all_proxy`, `ALL_PROXY` for an HTTPS target, told by its ALPN; `http_proxy` never read), "Bypass", "Proxy URLs", "Errors".
- env (new capability, cairn/spec/env.md): "The environment read for coroutines".
- notify (new capability, cairn/spec/notify.md): "Desktop notifications for coroutines", "No notification service".
- fs, process, time, random: "A catalogue module" each (`Module<'a>`, `Slot`, built from nothing, `Serve` for what it serves).

## MODIFIED Requirements

- features, "Capabilities and runtimes": `env` joins the capabilities, `notify-dbus` and `notify-zbus` name the notify backends, `vendored` builds libdbus too; the default is `std`, `env` and `rustls-ring`; `net` pulls io-socks, io-http (`connect` alone, no url crate) and secrecy.
- net, "io-free network answers": `tls_upgrade` verifies the name its request asks, whatever the stream connected to (a tunnel's target), refusing a stream naming no host.
- net, "One answer per network request": `Serve<Net, V>` alone, over io-free's whole `Net` group (streams, `NetTlsAccept`, datagram sockets and `NetWait` in one handle table, io-free's one-net-slot of 2026-12-09), replaces `answer`, `answer_tls_accept` and `answer_datagram`.
- net, "No wait": refused by that `Serve`.
- net, "Network settings per profile": the profiles come from `NetView::profiles`, each holding TLS and a proxy the host never reads.
- net, "Connect and write deadlines", "Read deadline": the deadlines come from the view, for the host's life.
- net, "TLS accepted as the server": the certificate comes from `NetView::tls_accept`.
- tls, "One rustls configuration per profile" and "Server certificate": a configuration is kept for the host's life, a new host reading the files again.
- fs, "One answer per filesystem request", random, "Random bytes for coroutines", time, "A clock and sleeps for coroutines": answered through `Serve`.

## REMOVED Requirements

- net: `NetHostStd::new(tls)`, `Default`, `set_profile`, `set_connect_timeout`, `set_write_timeout`, `set_read_timeout`, `set_tls_accept`, and the read deadline removed mid-life ("The read deadline leaves no timeout on the stream" had no setter left to exercise).
- net, tls: the refusal of an upgrade naming another host than the stream's.
- fs, random, time: `FsHostStd::answer`, `RandomHost::answer_bytes`, `TimeHostStd::answer_now` and `answer_sleep`.
