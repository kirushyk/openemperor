---
id: TASK-191
title: Devastator's two weapons
status: Done
assignee: []
created_date: '2026-11-24T18:50:00Z'
updated_date: '2026-11-24T19:31:00Z'
labels: []
dependencies: []
ordinal: 386000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The Devastator has a ground-only plasma gun and an air-capable missile launcher that fires on the move
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The plasma gun fires only at ground targets
- [x] #2 The missile launcher hits aircraft and fires while moving
- [x] #3 A test covers both
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The Devastator's launcher is now its own weapon: it picks its target, fires its three rockets on the move at aircraft or the ground, and reloads its HKDevastatorMissile ReloadCount of 80 updates apart from the plasma guns (60), which stand to fire and only at the ground.
<!-- SECTION:FINAL_SUMMARY:END -->
