# Contributing guide

Thank you for investing your time in contributing to io-free-hosts.

Whether you are a human or an AI agent, read these in order before touching the code:

1. the [Pimalaya README](https://github.com/pimalaya) for what the project is and how its repositories stack;
2. the [Pimalaya CONTRIBUTING](https://github.com/pimalaya/.github/blob/master/CONTRIBUTING.md) guide, which chains to the shared architecture and guidelines;
3. the inline header documentation, starting with src/lib.rs: it is the architecture document of this crate;
4. the [cairn/](./cairn) folder for the development history and living plans (the Cairn convention: spec/, changes/, log/).

Everything below documents only what differs from the Pimalaya standards.

## Cairn

This repository follows [Cairn](https://github.com/pimalaya/cairn): a living spec, reviewable change proposals and a dated log, kept next to the code. Non-trivial work starts with a change folder under cairn/changes, and nothing behavioural is done until its delta is folded into cairn/spec and an entry is appended to cairn/log. The activation stanza is [AGENTS.md](./AGENTS.md).

Every application on io-free answers its coroutines with these hosts, so a behaviour change here reaches all of them at once: name the consumers it moves in the proposal.

## Deliberately std

The hosts perform I/O, so the no_std layer checks of the org guide do not apply. The features run on two axes: the capabilities (`net`, `fs`, `process`, `time`, `random`) and the runtime (`std`). A host exists where a capability meets a runtime (`net::std::NetHostStd`); `random` needs none. A second runtime would add its own submodules next to `std`.

```sh
cargo build --no-default-features --features net        # TLS and proxy settings, no host
cargo build --no-default-features --features std,fs     # the blocking filesystem host
cargo build                                             # std and rustls-ring (default)
cargo build --no-default-features --features std,rustls-aws
cargo build --no-default-features --features std,native-tls
```
