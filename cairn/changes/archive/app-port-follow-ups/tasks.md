---
cairn: tasks
change: app-port-follow-ups
---

# Tasks

- [x] `NetHostStd::profile_add` and `NetProfileAddError`, the view copied on write
- [x] tests/module.rs: a profile added to a built App tunnels through its proxy, added again refused; a profile of the view refused
- [x] Handshake deadline of upgrades and accepts: connect timeout, else read timeout
- [x] tests/net.rs: an upgrade and an accept without a connect timeout answer `TimedOut` under the read timeout, both seen blocking past the 5 s bound against the connect-only rule
- [x] `ServeAsync<RandomBytes>` for `RandomHost`, tests/random.rs through `app_async!`
- [x] Spec folded (net, random), CHANGELOG, log
