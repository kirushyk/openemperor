---
id: TASK-240
title: Death Hand missile shows all the way to its landing
status: Done
assignee: []
created_date: '2026-12-01T00:32:00Z'
updated_date: '2026-12-01T00:32:00Z'
labels: []
dependencies: []
ordinal: 436000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The Death Hand's missile model has an HK_warhead part, as the palace's has; the palace's rule hiding its warhead during Stationary frames hid the missile for frames 0-40 of each 100-frame Move loop, so it vanished for much of its flight, its arrival included.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The missile is drawn at every point of its flight
- [x] #2 The palace still hides its warhead while it stands
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Only a model with a Move Start run (the palace) has its HK_warhead treated as the warhead it raises and hides while standing. The missile model is drawn whole through its Move loop; a disc test checks it every tenth of a second for 8 s. Regression from 9cce23f.
<!-- SECTION:FINAL_SUMMARY:END -->
