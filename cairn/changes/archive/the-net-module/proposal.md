---
cairn: change
id: the-net-module
status: landed
created: 2026-12-09
---

# The net module

## Why

io-free's change the-app-catalogue (io-free cairn/changes/the-app-catalogue, owner rulings of 2026-12-09) replaces each application's hand-written pump loops and host wiring with a flat catalogue of modules declared by `app!`. io-free-hosts provides those modules. The proxy decision, left to each application's connect coroutine by hosts-know-no-proxy (2026-12-08), moves into the net module's own coroutine: the configuration decides, the application only declares its catalogue.

This reverses two points of 2026-12-08: the applications no longer compose proxy handshakes themselves, and the net module's configuration view becomes the one shared proxy and TLS shape, here beside the module, still out of every protocol crate.

## What

- Every host implements `Serve<Q>` (std) or `ServeAsync<Q>` (later runtimes) for what it serves, and is declared as a module with io-free's `host!`: `net::std`, `fs::std`, `process::std`, `time::std`, `random`, `env::std`, `notify::*`.
- `NetHostStd` is built from the net module's configuration view: TLS per `NetProfile`, timeouts. No constructor argument or setter is left for an application to pass.
- The net module answers `NetConnect` through a decision coroutine run on the same `App`: direct, SOCKS5 (io-socks), HTTP `CONNECT` (io-http), or the system's proxy read through `EnvGet`, then `NetTlsUpgrade` to the target. The host itself still knows no proxy: it only sees the connects, reads, writes and upgrades the coroutine yields.
- `EnvGet` and `NotifySend` get std hosts; notify backends by feature.

The delta is written once io-free's spike has settled the trait and macro shapes. Consumers: every application, which drops its `NetHostStd::new` sites, its pump loops and its proxy glue.
