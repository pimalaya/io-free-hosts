---
cairn: change
id: app-port-follow-ups
status: landed
created: 2026-12-09
---

# App port follow-ups

## Why

The applications' port onto the app catalogue must change nothing a user sees (owner rule), and an application only declares its catalogue, it writes no host. Three gaps broke that:

- himalaya resolves its SMTP proxy password at the first send, as before the port, so the SMTP profile joins the net view after the `App` is built. `NetHostStd` had no way to take a profile once built, so himalaya wrote a host of its own (src/app/late.rs, two `NetHostStd` and a handle bit).
- Before the port, a STARTTLS handshake of pimalaya-stream's `Stream` ran under the read timeout its socket carried. `NetHostStd` bounds the handshakes of `tls_upgrade` and `tls_accept` by the connect timeout only, so an application leaving the connect timeout `None` (sirup) waits for ever on a silent handshake.
- `RandomHost` implemented `Serve` only, so an `app_async!` catalogue could not name `io_free_hosts::random` (io-imap's and io-smtp's tokio examples wrote their own).

## What

- `NetHostStd::profile_add(NetProfile, NetProfileView) -> Result<(), NetProfileAddError>`: adds a profile to a built host, its TLS built as for the others, the front reading its proxy; a profile the host holds is refused (`NetProfileAddError::Exists`), so a configured profile is never overwritten. The host takes its own copy of a shared view.
- The handshakes of `tls_upgrade` and `tls_accept` wait the connect timeout, else the read timeout of the stream's profile. An application setting a connect timeout keeps today's bound; one setting only a read timeout gets pimalaya-stream's back.
- `RandomHost` implements `ServeAsync`.

Consumers moved: himalaya (drops src/app/late.rs for `profile_add`), sirup (its STARTTLS bounded again, no code change). Every other consumer sets a connect timeout or neither, so nothing changes for it.
