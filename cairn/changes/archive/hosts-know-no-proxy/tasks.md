---
cairn: tasks
change: hosts-know-no-proxy
---

# Tasks

- [x] Remove src/proxy.rs and src/proxy/, examples/proxy.rs, tests/proxy.rs and the proxy tests of tests/net.rs
- [x] Drop io-proxy, url, percent-encoding and secrecy, and the io-proxy patch; re-lock without upgrading what stays
- [x] `NetHostStd::new(tls)`, `set_profile(profile, tls)`, the profile settings without a proxy
- [x] net/std/connect.rs: direct TCP connect, each address within the connect timeout
- [x] README, CONTRIBUTING, lib and net headers, CHANGELOG
- [x] Fold into spec (features, net), log, archive
