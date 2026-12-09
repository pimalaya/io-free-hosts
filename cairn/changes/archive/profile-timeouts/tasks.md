---
cairn: tasks
change: profile-timeouts
---

- [x] `NetProfileView::connect_timeout`, `read_timeout`, `write_timeout`, `None` taking the view's
- [x] `NetHostStd` resolves each stream's deadlines from its profile (connect, TLS upgrade and accept, read, write)
- [x] Test: a profile with its own read timeout times out at its deadline while profile 0 keeps the view's (`a_profile_read_deadline_replaces_the_view_one_for_its_streams`, seen failing against the view-only rule: blocked past the 5 s bound)
- [x] Spec net.md folded (ADDED "Deadlines per profile", MODIFIED "Connect and write deadlines" and "Read deadline")
- [x] CHANGELOG
- [x] Log entry
