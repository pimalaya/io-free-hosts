---
cairn: change
id: io-free-hosts
status: landed
created: 2026-12-08
---

# io-free-hosts

## Why

The owner's review of pimalaya-stream on 2026-12-08 found the name no longer fits: the crate is a collection of hosts for io-free coroutines, the blocking `Stream` being a legacy beside them. The owner ruled to archive pimalaya/stream read-only and carry the code on in a new repository, pimalaya/io-free-hosts, ready for a second runtime (tokio) later, with concise docs and a smaller public surface.

## What

- Rename the crate to io-free-hosts (lib `io_free_hosts`), version 0.1.0, description "Hosts for io-free coroutines". pimalaya-stream stays frozen at 0.4.x on crates.io and in the archived repository.
- Drop `stream::Stream` and `retry`: `NetHostStd` never used them, and their users (sirup, unfog, io-smtp's tests) keep pimalaya-stream 0.4.x.
- Features on two axes: capabilities `net`, `fs`, `process`, `time`, `random`, and the runtime `std`. Hosts live in their runtime submodule with a runtime suffix: `net::std::NetHostStd`, `fs::std::FsHostStd`, `process::std::ProcessHostStd`, `time::std::TimeHostStd`; `RandomHost` needs no runtime.
- `FsHostStd`: the per-request methods become private, the public surface being `new`, `hold`, `release` and `answer`. `RandomHost::bytes` becomes private.
- `NetHostStd::adopt` becomes `attach`, the private `insert` becomes `store`.
- tls split into tls.rs (settings), tls/error.rs, tls/rustls.rs (the pinned verifier folded in) and tls/native_tls.rs; proxy split into proxy.rs, proxy/error.rs, proxy/url.rs, proxy/env.rs and proxy/std.rs.
- Every doc and comment cut to what it must say.

Consumers: every crate depending on pimalaya-stream moves to io-free-hosts at its next re-pin (see the log entry for the exact edits).
