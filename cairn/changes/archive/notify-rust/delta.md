---
cairn: delta
change: notify-rust
---

## ADDED Requirements

### Requirement: Native notification centres

`notify::rust` SHALL exist on macOS and Windows only, when `notify-rust` is on, pulling notify-rust with no feature (its native backends; neither D-Bus library nor image support); on any other target the feature SHALL build and add nothing. It SHALL export `Module<'a>` and `Slot` (`slot::Notify`), be built from nothing and serve blocking catalogues (`Serve`), showing the notification's summary and body through notify-rust's `Notification::show` under the platform's default application. notify-rust's error telling no kind, every failure SHALL be `NotifySendError::Failed`, the error whole as its source, and the module SHALL never answer `Unavailable`. On macOS notify-rust sends as its handle drops, keeping the error to itself, so the module answers success there.

#### Scenario: A catalogue on macOS or Windows
- GIVEN a build for macOS or Windows with `notify-rust`
- WHEN an application names `io_free_hosts::notify::rust` in its `app!`
- THEN its `App` builds, no notification sent until a coroutine asks one

## MODIFIED Requirements

### Requirement: Desktop notifications for coroutines

"Each notify module" becomes "Each D-Bus notify module"; the rest is unchanged.

### Requirement: No notification service

"A module whose session bus cannot be reached" becomes "A D-Bus module whose session bus cannot be reached"; the rest is unchanged.

### Requirement: Capabilities and runtimes (features.md)

Adds: `notify-rust` SHALL pull notify-rust on macOS and Windows only, building and adding nothing elsewhere.

## REMOVED Requirements
