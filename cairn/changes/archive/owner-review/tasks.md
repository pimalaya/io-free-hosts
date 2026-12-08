---
cairn: tasks
change: owner-review
---

# Tasks

- [x] 1. Identity: Cargo.toml description, README opening and features, lib.rs header; `//! # Title` on every file
- [x] 2. `Stream`, `retry`, `proxy` documented as the blocking transport beside `NetHost`; what would move if they went internal listed in the log
- [x] 3. `NetHost::set_tls_accept`, `tls_accept`, `answer_tls_accept`, `adopt`; `bind`, `send_to`, `answer_datagram`, `NetWait` refused; tests over loopback (rustls and Native TLS accept, no certificate, datagram, wait refused)
- [x] 4. `anyhow` dropped: `ProxyError`, `StreamError`, `TlsError` by hand
- [x] 5. Features by capability (`std` removed, `net` takes it, providers imply `net`, `process` alone); consumer edits listed in the log, none made
- [x] 6. net.rs split into connect, tls, datagram, socket, transport; `NetSocketWait`; TLS builders into tls.rs and tls/pinned.rs
- [x] 7. proxy.rs compared with io-proxy: nothing duplicated, nothing moved
- [x] 8. Guard at zero
- [x] 9. Public-API tests to tests/ (proxy, process, an adopted stream's timeouts); the rest stays in src/, each needing a private item
- [x] Gates: tests all features, each feature alone, clippy `-D warnings`, `cargo doc` with warnings denied, `-D missing_docs`, guard, cairn verify
- [x] io-smtp built against this crate, on a copy (its tree untouched)
- [x] Fold into spec, log, archive; CHANGELOG
- [ ] Owner: version bump (0.5.0) before any consumer moves, see the log
- [ ] Owner: consumer manifest edits, see the log
