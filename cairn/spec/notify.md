---
cairn: spec
capability: notify
status: current
---

# Notify

The notify modules of an application's catalogue, answering io-free's `NotifySend` through the desktop's notification service. On the freedesktop.org Notifications interface of the session bus, one module per D-Bus library, each behind its feature: `notify::dbus` over libdbus (`notify-dbus`, built from source with `vendored`), `notify::zbus` over zbus (`notify-zbus`), blocking and asynchronous. On macOS and Windows, `notify::rust` over notify-rust (`notify-rust`), reaching the platform's own notification centre. A platform with neither supplies its own module: the Android app's answers through the platform's notification manager, outside this crate.

### Requirement: Desktop notifications for coroutines

Each D-Bus notify module SHALL export `Module<'a>` and `Slot`, naming io-free's `slot::Notify`, the module built from nothing and connecting to the session bus at its first notification. It SHALL call `Notify` with the notification's summary and body, named after the running program's file name, with no icon nor action, the service's own expiry, and the `sound-name` hint, a string, when `NotifySendParams::sound_name` names a sound (no hint otherwise), waiting 5 s at most for the answer. `notify::zbus` SHALL serve blocking (`Serve`) and asynchronous (`ServeAsync`) catalogues alike, zbus running its own executor.

#### Scenario: An alarm asking its sound
- GIVEN a notification whose `sound_name` is `alarm-clock-elapsed`
- WHEN `notify::dbus` or `notify::zbus` builds its `Notify` call
- THEN the hints hold `sound-name` set to `alarm-clock-elapsed`, and a notification naming no sound carries no hint

### Requirement: No notification service

A D-Bus module whose session bus cannot be reached, or whose bus has no notification service (the bus answering `ServiceUnknown`, `NameHasNoOwner`, `NoReply` or `Spawn.ServiceNotFound`), SHALL answer `NotifySendError::Unavailable`, and SHALL try to connect again at the next notification. Any other failure SHALL be `NotifySendError::Failed`, the library's error whole as its source.

#### Scenario: A headless machine
- GIVEN a session bus address leading nowhere
- WHEN a coroutine asks two notifications, on a blocking catalogue holding `notify::dbus`, on one holding `notify::zbus`, and on an asynchronous one holding `notify::zbus`
- THEN each answers `Unavailable`, and the coroutine goes on

### Requirement: Native notification centres

`notify::rust` SHALL exist on macOS and Windows only, when `notify-rust` is on, pulling notify-rust with no feature (its native backends; neither D-Bus library nor image support); on any other target the feature SHALL build and add nothing. It SHALL export `Module<'a>` and `Slot` (`slot::Notify`), be built from nothing and serve blocking catalogues (`Serve`), showing the notification's summary and body through notify-rust's `Notification::show` under the platform's default application, with notify-rust's `sound_name` when `NotifySendParams::sound_name` names a sound. notify-rust's error telling no kind, every failure SHALL be `NotifySendError::Failed`, the error whole as its source, and the module SHALL never answer `Unavailable`. On macOS notify-rust sends as its handle drops, keeping the error to itself, so the module answers success there.

#### Scenario: A catalogue on macOS or Windows
- GIVEN a build for macOS or Windows with `notify-rust`
- WHEN an application names `io_free_hosts::notify::rust` in its `app!`
- THEN its `App` builds, no notification sent until a coroutine asks one
