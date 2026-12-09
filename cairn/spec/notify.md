---
cairn: spec
capability: notify
status: current
---

# Notify

The notify modules of an application's catalogue, answering io-free's `NotifySend` through the desktop's notification service, the freedesktop.org Notifications interface on the session bus. One module per D-Bus library, each behind its feature: `notify::dbus` over libdbus (`notify-dbus`, built from source with `vendored`), `notify::zbus` over zbus (`notify-zbus`), blocking and asynchronous. A platform without a session bus supplies its own module: the Android app's answers through the platform's notification manager, outside this crate.

### Requirement: Desktop notifications for coroutines

Each notify module SHALL export `Module<'a>` and `Slot`, naming io-free's `slot::Notify`, the module built from nothing and connecting to the session bus at its first notification. It SHALL call `Notify` with the notification's summary and body, named after the running program's file name, with no icon, action or hint and the service's own expiry, waiting 5 s at most for the answer. `notify::zbus` SHALL serve blocking (`Serve`) and asynchronous (`ServeAsync`) catalogues alike, zbus running its own executor.

### Requirement: No notification service

A module whose session bus cannot be reached, or whose bus has no notification service (the bus answering `ServiceUnknown`, `NameHasNoOwner`, `NoReply` or `Spawn.ServiceNotFound`), SHALL answer `NotifySendError::Unavailable`, and SHALL try to connect again at the next notification. Any other failure SHALL be `NotifySendError::Failed`, the library's error whole as its source.

#### Scenario: A headless machine
- GIVEN a session bus address leading nowhere
- WHEN a coroutine asks two notifications, on a blocking catalogue holding `notify::dbus`, on one holding `notify::zbus`, and on an asynchronous one holding `notify::zbus`
- THEN each answers `Unavailable`, and the coroutine goes on
