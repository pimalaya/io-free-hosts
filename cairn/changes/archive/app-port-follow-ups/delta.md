---
cairn: delta
change: app-port-follow-ups
---

# Delta

## ADDED Requirements

- net, "Network settings per profile": `NetHostStd::profile_add`, refusing a profile the host holds with `NetProfileAddError::Exists`, the host copying a shared view; scenario "A profile added to a built App".
- net, "Connect and write deadlines": scenario "A STARTTLS peer that never answers, no connect timeout".
- random, "A catalogue module": `ServeAsync` beside `Serve`; scenario "An asynchronous catalogue".

## MODIFIED Requirements

- net, "Connect and write deadlines", "Read deadline", "Deadlines per profile", "Socket operations run again" and "TLS accepted as the server": without a connect timeout, the handshakes of `tls_upgrade` and `tls_accept` wait the read timeout.

## REMOVED Requirements

None.
