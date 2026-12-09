---
cairn: delta
change: profile-timeouts
---

## ADDED Requirements

### Requirement: Deadlines per profile

A profile MAY replace the view's deadlines for the streams opened with it: `NetProfileView::connect_timeout`, `read_timeout` and `write_timeout`, each `None` by default, taking the view's. `NetHostStd` SHALL apply the timeouts of the profile a stream was opened with: the connect timeout to its connect and to the handshakes of `tls_upgrade` and `tls_accept`, the read timeout to a read asking none, the write timeout to its writes and to the records a TLS read sends. A stream attached is of profile 0, taking the view's timeouts when the view holds no profile 0. Since `None` takes the view's, a profile cannot wait for ever under a view's timeout. A profile setting none SHALL behave exactly as the view's deadlines say.

#### Scenario: Two read deadlines on one host
- GIVEN a host with a read timeout of 60 s, whose profile 1 sets its own of 100 ms
- WHEN a stream of profile 1 and a stream of profile 0 are read with no timeout, the peer of profile 0 replying 300 ms later
- THEN the read of profile 1 answers `TimedOut` after 100 ms at least and within seconds, and the read of profile 0 gets the reply

## MODIFIED Requirements

### Requirement: Connect and write deadlines

`NetHostStd` SHALL hold a connect timeout and a write timeout, `NetView::connect_timeout` and `NetView::write_timeout`, both `None` by default, for every profile setting none of its own (see "Deadlines per profile"). Under a connect timeout, each socket operation of opening a stream SHALL wait that long at most: the TCP connect to each address the name resolves to and the TLS handshake of an implicit TLS endpoint, of `tls_upgrade` and of `tls_accept`, under each TLS provider. Those timeouts SHALL NOT bound a later request, each setting the timeout it wants (see "Socket timeouts set only when they change"). Under a write timeout, each socket write of `write` SHALL wait that long at most, and a write timing out SHALL drop its stream. Under rustls, the records a session sends while `read` reads (an alert refusing a TLS 1.2 renegotiation) SHALL wait the write timeout too, a write failing there dropping the stream; rustls holds a key update back for the next write. Under native-tls the platform library decides what a read sends, each such write waiting the write timeout too, one timing out being a socket not ready to the read. A timeout passing SHALL answer `NetError::TimedOut`, and a zero timeout SHALL stand for the shortest a socket takes. Without timeouts, connects and writes SHALL wait as long as the peer takes. The connect timeout bounds each address apart, so a name resolving to several addresses may take it once per address. The name resolution and the connect of a Unix-domain socket are not bounded, std offering no timeout for either: only the system resolver's own timeouts end a resolution.

#### Scenario: A server that never answers the ClientHello
- GIVEN a host with a connect timeout of 100 ms
- WHEN it connects to a TLS endpoint that accepts the connection and sends nothing
- THEN the connect answers `TimedOut` within seconds, not when the server closes

#### Scenario: A TLS read writing to a peer that reads nothing
- GIVEN a host with a write timeout of 100 ms and a rustls stream whose peer reads nothing, its socket buffers full
- WHEN a read processes a record the session must answer
- THEN the read answers `TimedOut` within seconds and the stream is dropped, its next request failing

#### Scenario: A peer that stops reading
- GIVEN a host with a write timeout of 100 ms and a stream whose peer reads nothing
- WHEN it writes 64 MiB
- THEN the write answers `TimedOut` and the stream's next write fails

#### Scenario: A stream opened under a deadline
- GIVEN a host with a connect timeout of 100 ms
- WHEN its stream is read with no timeout and the reply comes 300 ms later
- THEN the read gets the reply

### Requirement: Read deadline

`NetHostStd` SHALL hold a read timeout, `NetView::read_timeout`, `None` by default, for every profile setting none of its own (see "Deadlines per profile"). A read asking no timeout, through `read` or the module's `serve`, SHALL take it: each socket read SHALL wait that long at most, then answer `NetError::TimedOut`. A read asking a timeout SHALL keep its own, a zero one still reading without blocking. A zero read timeout SHALL stand for the shortest a socket takes. Without it, a read asking none SHALL wait as long as the peer takes.

#### Scenario: A silent server
- GIVEN a host with a read timeout of 100 ms and a stream whose peer sends nothing
- WHEN a coroutine reads it with no timeout, through the catalogue
- THEN the read answers `TimedOut` within seconds

#### Scenario: A zero-timeout read
- GIVEN a host with a read timeout of 100 ms and an idle stream
- WHEN it is read 100 times with a zero timeout
- THEN every read answers `TimedOut` at once, the 100 under 50 ms

## REMOVED Requirements
