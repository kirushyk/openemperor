---
id: TASK-199
title: Battle music goes on after the lid is shut
status: Done
assignee: []
created_date: '2026-11-24T19:49:00Z'
updated_date: '2026-11-24T19:52:00Z'
labels: []
dependencies: []
ordinal: 394000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
After the laptop lid is closed and opened, the battle track can end with no next one for minutes
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A track that ended while the machine slept is followed at once by the next
- [x] #2 A test covers it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The shim now says whether the music queue still plays (running, with samples or buffers left); the menus' and battle's next track starts when the last one's time is up or it has stopped sooner, as over a sleep, which Instant does not count. music::next_due holds the rule and is tested.
<!-- SECTION:FINAL_SUMMARY:END -->
