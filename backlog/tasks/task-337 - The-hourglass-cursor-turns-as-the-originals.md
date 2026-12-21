---
id: TASK-337
title: The hourglass cursor turns as the original's
status: Done
assignee: []
created_date: '2026-12-20T21:55:00Z'
updated_date: '2026-12-20T22:10:00Z'
labels: []
dependencies: []
ordinal: 535000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The wait cursor shows but does not rotate.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The hourglass cursor animates as GAME.EXE animates it
- [x] #2 A test covers its frames
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The hourglass's model turns end over end. draw_tilted chose standing or lying projection from its current pose, so it snapped between the two. It now decides from its first pose, so it turns smoothly. A disc test checks that no frame jumps.
<!-- SECTION:FINAL_SUMMARY:END -->
