---
cairn: spec
capability: random
status: current
---

# Random

The random module of an application's catalogue, answering io-free's `RandomBytes`, under the `random` feature, which needs no runtime. A coroutine has no source of random bytes: one needing a nonce, a boundary or a unique name asks its host, and `RandomHost` answers from the operating system's secure source.

### Requirement: Random bytes for coroutines

Under the `random` feature, `RandomHost` SHALL serve `RandomBytes` with exactly the number of bytes asked, drawn from the operating system's cryptographically secure source, none for a zero count. A failure of that source SHALL be answered `RandomError::Failed` with the source's error whole as its source, and no weaker source SHALL be tried.

#### Scenario: A nonce drawn twice
- GIVEN a coroutine asking 18 random bytes, twice
- WHEN the host answers both
- THEN each reply holds 18 bytes, and the two differ

#### Scenario: No byte asked
- GIVEN a coroutine asking zero random bytes
- WHEN the host answers
- THEN the reply is empty, not an error

### Requirement: A catalogue module

`random` SHALL export `Module<'a>`, naming `RandomHost`, and `Slot`, naming io-free's `slot::Random`, the module needing no runtime: an application names it `random: io_free_hosts::random;`. It SHALL be built from nothing. `RandomHost` SHALL implement io-free's `ServeAsync` as well as `Serve`, answering the same way, so an `app_async!` catalogue names it too, under any runtime.

#### Scenario: An asynchronous catalogue
- GIVEN an `app_async!` catalogue naming `io_free_hosts::random`
- WHEN a coroutine asks 18 random bytes, then none
- THEN it gets 18 bytes, then an empty reply
