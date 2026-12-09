---
cairn: spec
capability: env
status: current
---

# Env

The env modules of an application's catalogue, under the `env` feature, answering io-free's `EnvGet`. A coroutine reads no environment of its own: one needing a variable (the system's proxy, an XDG path) asks it, and the env module answers. An application, or a test, overrides the module to answer from its configuration.

### Requirement: The environment read for coroutines

Under the `env` and `std` features, `env::std` SHALL export `Module<'a>`, naming `EnvHostStd`, and `Slot`, naming io-free's `slot::Env`, the module built from nothing. It SHALL answer `EnvGet` with the process's variable, `None` when unset or not valid Unicode.

#### Scenario: An unset variable
- GIVEN a variable the process does not have
- WHEN a coroutine run on a catalogue holding `env::std` asks it
- THEN it gets `None`
