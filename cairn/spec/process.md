---
cairn: spec
capability: process
status: current
---

# Process

The blocking process module of an application's catalogue, under the `process` and `std` features. A coroutine needing a program run (a secret command, a sendmail) asks `ProcessExec`, and `ProcessHostStd` answers it.

### Requirement: A program run for a coroutine

`ProcessHostStd::exec` SHALL run a program to its end and report its exit code, standard output and standard error. A program given input SHALL read it from a pipe; one given none SHALL read the terminal when `terminal` is set and there is one, else nothing. A program failing to start, an empty command included, SHALL be reported with no exit code and the reason on its standard error.

#### Scenario: A program that does not exist
- GIVEN a command naming no program on the path
- WHEN it is run
- THEN the output has no exit code and says why on its standard error

### Requirement: A catalogue module

`process::std` SHALL export `Module<'a>`, naming `ProcessHostStd`, and `Slot`, naming io-free's `slot::Process`. The module SHALL be built from nothing, lending no terminal, and SHALL serve `ProcessExec` with `exec`; an application lending the terminal sets `terminal` on its `App`'s module.
