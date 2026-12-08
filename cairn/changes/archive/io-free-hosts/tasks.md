---
cairn: tasks
change: io-free-hosts
---

# Tasks

- [x] Package, README, CONTRIBUTING, SECURITY, flake description and docs.rs links renamed
- [x] `Stream`, `retry`, their tests, examples and specs removed; examples rewritten on `NetHostStd`, the client certificate test ported to it
- [x] `std` runtime feature, hosts in runtime submodules with a suffix
- [x] `FsHostStd` per-request methods private, five inlined into `answer`; tests/fs.rs through `answer`
- [x] `RandomHost::bytes` private; tests/random.rs through `answer_bytes`
- [x] `attach` and `store`
- [x] tls and proxy split by concern
- [x] Docs cut
- [x] Tests, feature sets, clippy, docs, guard, cairn verify
- [x] Fold into spec, log, archive; CHANGELOG
