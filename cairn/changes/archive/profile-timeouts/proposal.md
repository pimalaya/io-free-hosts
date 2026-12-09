---
cairn: change
id: profile-timeouts
status: landed
created: 2026-12-09
---

# Deadlines per profile

## Why

`NetView` holds one connect, read and write timeout for every profile, so an application cannot give DNS a 10 s connect and HTTP a 60 s one. io-pim-discovery's old std client did; its port onto io-free-hosts had to pick one deadline for both.

## What

- `NetProfileView` gains `connect_timeout`, `read_timeout` and `write_timeout`, each `Option<Duration>`, `None` by default and meaning "the view's".
- `NetHostStd` resolves the timeouts of a stream from the profile it was opened with: the connect timeout for `connect`, `tls_upgrade` and `tls_accept`, the read timeout for a read asking none, the write timeout for `write` and for the records a TLS read sends. A stream attached is of profile 0, taking the view's when the view holds no profile 0.
- A profile cannot wait for ever under a view's timeout (`None` takes the view's): no consumer asks for it, and an `Option<Option<Duration>>` would cost every caller for that case alone.

The shape is additive: a `NetProfileView` built from `Default` (every existing caller builds it with `..Default::default()`) behaves exactly as before. A struct literal naming every field (`NetProfileView { tls, proxy }`) no longer compiles; the crate is unreleased, so this is not a break of a published API.

## Consumers

Any io- crate or application on `net::std`; nothing moves until a profile sets a timeout. io-pim-discovery can give its DNS profile and its HTTP profile their own deadlines again.
