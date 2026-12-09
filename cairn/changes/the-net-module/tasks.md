---
cairn: tasks
change: the-net-module
---

# Tasks

Driven by io-free's the-app-catalogue, phase 3, after its spike and its phase 2.

- [ ] delta.md from the spike's shapes
- [ ] `Serve` for every host, modules declared with `host!`
- [ ] `NetHostStd` built from the net module's view
- [ ] The net decision coroutine: direct, SOCKS5, HTTP `CONNECT`, `System` through `EnvGet`, `no_proxy`, then `NetTlsUpgrade` to the target
- [ ] The view type: profiles with TLS, proxy, credentials as `SecretString`
- [ ] `env::std`, `notify::*` backends
- [ ] Live proxy tests against Docker SOCKS5 and HTTP proxies, through `app!`
- [ ] Fold into spec, log, CHANGELOG, archive
