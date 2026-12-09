---
cairn: log
change: app-port-follow-ups
landed: 2026-12-09
---

# App port follow-ups

Three gaps the applications' port onto the app catalogue left, under the owner's rule that nothing a user sees changes and that an application only declares its catalogue.

`NetHostStd::profile_add(NetProfile, NetProfileView)` adds a profile to a host already built. Its TLS settings are kept as those of the view's profiles (rustls configurations built at its first handshake per ALPN list), and the profile joins the host's view, copied on write (`Arc::make_mut`) when shared, so the front's `net_connect` reads its proxy and `deadlines` its timeouts while the configuration the App was built from stays as it was. A profile the host holds, of the view or added before, is refused with the new `NetProfileAddError::Exists(NetProfile)`, its settings kept, keeping the spirit of the removed setters: no setting is ever replaced. himalaya asked it: its SMTP profile, whose proxy password command runs at the first send, joins the IMAP session's App late, and it had written a host of its own for that.

The handshakes of `tls_upgrade` and `tls_accept` wait the connect timeout of the stream's profile, else its read timeout (private `NetDeadlines::handshake`). pimalaya-stream 0.4's `Stream::upgrade_tls` ran the handshake on a socket carrying the read timeout `Stream::new` armed from its `Retry::Until`, so a STARTTLS handshake never waited for ever under a read timeout; the connect-only rule (since 2026-12-06) let sirup, which sets a read timeout and no connect timeout, block for ever on a silent STARTTLS peer. Where a connect timeout is set the bound is unchanged, which keeps neverest's documented "a TLS handshake waits `NET_TIMEOUT`"; the implicit TLS connect keeps the connect timeout alone, pimalaya-stream having bounded none there.

`RandomHost` implements `ServeAsync<RandomBytes>`, answering as `Serve` does, so an `app_async!` catalogue names `io_free_hosts::random`. io-imap's and io-smtp's tokio examples keep their own module.

## Tests

With all features, on io-free, io-http and io-socks by path: 138 passed and 10 ignored (8 live proxy tests, 2 doctests). New: tests/module.rs `a_profile_added_to_a_built_app_connects_through_its_proxy` (unknown before the add, tunnels through the added profile's SOCKS5 proxy after, refused when added again, the configuration's view unchanged) and `a_profile_of_the_view_is_refused`; tests/net.rs `a_starttls_upgrade_without_a_connect_deadline_waits_the_read_one` and `a_tls_accept_without_a_connect_deadline_waits_the_read_one`, both blocking past the 5 s bound against the connect-only rule (checked by putting it back); tests/random.rs `an_async_coroutine_is_answered_by_the_host` through `app_async!`.

Capabilities moved: net ("Network settings per profile", "Connect and write deadlines", "Read deadline", "Deadlines per profile", "Socket operations run again", "TLS accepted as the server"), random ("A catalogue module").
