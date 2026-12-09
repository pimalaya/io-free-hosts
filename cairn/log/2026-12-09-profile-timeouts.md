---
cairn: log
change: profile-timeouts
landed: 2026-12-09
---

# Deadlines per profile

`NetProfileView` gains `connect_timeout`, `read_timeout` and `write_timeout` (`Option<Duration>`, `None` taking the view's). `NetHostStd` resolves a stream's deadlines from the profile it was opened with, through one private `deadlines(profile)` lookup used by `connect`, `tls_upgrade`, `tls_accept`, `read` and `write`; a profile the view does not hold (an attached stream when the view has no profile 0) takes the view's. A `NetProfileView` built from `Default` behaves as before. Asked by io-pim-discovery's port, whose old std client gave DNS a 10 s connect and HTTP a 60 s one.

A profile cannot wait for ever under a view's timeout, `None` meaning "the view's"; left out on purpose until a consumer needs it.

## Tests

121 before, 122 after with all features (8 live tests and 2 doctests ignored, unchanged). tests/net.rs `a_profile_read_deadline_replaces_the_view_one_for_its_streams`: a view reading 60 s, profile 1 reading 100 ms; the profile 1 stream answers `TimedOut` after 100 ms while the profile 0 stream gets a reply sent 300 ms later. Against the view-only rule it blocks past the 5 s bound. tests/module.rs builds its `NetProfileView` with `..Default::default()`.

Capabilities moved: net ("Deadlines per profile" added; "Connect and write deadlines" and "Read deadline" now hold for every profile setting none of its own).
