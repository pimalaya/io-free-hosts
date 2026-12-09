---
cairn: log
change: app-catalogue-follow-ups
landed: 2026-12-09
---

# App catalogue follow-ups

Owner-requested fixes after the app catalogue (io-free cairn/changes/the-app-catalogue, journal "Follow-ups noted"), under the owner's principle that the catalogue is internal machinery: no user-visible behaviour changes.

The environment's proxy is read again as io-free-hosts read it at ccb8bfb (src/proxy/env.rs), one behaviour for every library and connection. `net_connect` reads `no_proxy` then `NO_PROXY` (an empty value or one that is not valid Unicode is unset), then the first set of `all_proxy`, `ALL_PROXY`, `https_proxy`, `HTTPS_PROXY` for every target: the ALPN-based HTTPS detection and its separate list are gone. A value that is not valid Unicode fails naming the variable again (`NetProxyError::NotUtf8`, `Invalid all_proxy: Value is not UTF-8`), which needed io-free's `EnvGet` to tell it from an unset variable (`EnvGetError::NotUnicode`). `net_proxy_bypass` takes the old loopback rule back: `localhost`, names under `.localhost`, `127.0.0.1` and `::1` as spelled, a bracketed IPv6 literal unbracketed, so the rest of 127/8 goes through the proxy again. The decision logs its source again (`no_proxy`, the variable, `direct`, `config`). The old unit tests of `from_vars` are ported as scenarios of tests/connect.rs. Two deliberate differences from ccb8bfb stay, for the owner to rule: the messages keep the family's capitalised casing (`Invalid all_proxy: Unsupported proxy scheme ...`, ccb8bfb wrote them lowercase), and a malformed URL is described by the hand-written parser of the-net-module (`Proxy url http://proxy.corp has an invalid port`) rather than by the url crate's errors (`parse proxy url: invalid port number`), the url crate being left out for its IDNA tables.

`net::std` shares its view: `NetHostStd` borrows nothing, built from an `Arc<NetView>` (`Module::View = Arc<NetView>`, the configuration `AsRef<Arc<NetView>>`), each profile's TLS settings cloned once at build. An `App` holding it outlives the configuration it was built from, so applications keeping an `App` beside a long-lived session no longer `Box::leak` their view (tests/client.rs and tests/net.rs dropped their own leaks). `NetView` keeps `AsRef<NetView>`; a configuration that is the view alone is now a newtype of the application's, since no crate may implement `AsRef<Arc<NetView>>` for an `Arc`.

The notify modules send `NotifySendParams::sound_name`: `notify::dbus` and `notify::zbus` as the `sound-name` hint (unit tests inspect the hints built, no notification is sent), `notify::rust` through notify-rust's `sound_name`, as carillon's `AUDIO` alarm asked through notify-rust before.

`FsHostStd` answers `FsFileRead` and `FsPathMeta`, whose path is now io-free's `FsPath`, at the exact path: its bytes on Unix, its WTF-8 decoded on Windows. `fs::std::fs_path_from_std` and `fs_path_to_std` convert a std `Path` both ways, so pimalaya-config's loader reads a `-c` path that is not UTF-8 exactly. Held files compare their path byte for byte, as before.

Tests: 133 passed and 10 ignored with all features (8 live proxy tests against Docker, not run; 2 doctests), on io-free and io-http by path. New: the shared-view `App<'static>` (tests/answer.rs), the non-Unicode variable through `env::std` in a child process (tests/env.rs), the system proxy scenarios (tests/connect.rs), the notify hints (src/notify), WTF-8 round trips (src/fs/std.rs) and a file whose name is not UTF-8 (tests/fs.rs). Cargo.lock lost a stale `[[patch.unused]]` io-oauth entry at the first build.

Capabilities moved: proxy, net, env, notify, fs.
