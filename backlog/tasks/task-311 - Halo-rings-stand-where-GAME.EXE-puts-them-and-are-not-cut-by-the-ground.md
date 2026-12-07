---
id: TASK-311
title: Halo rings stand where GAME.EXE puts them and are not cut by the ground
status: In Progress
assignee: []
created_date: '2026-12-07T15:05:00Z'
updated_date: '2026-12-07T15:09:00Z'
labels: []
dependencies: []
ordinal: 507000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: the health circles are too low and not visible because they are z-cut.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The halo lies at GAME.EXE's height
- [ ] #2 It is not hidden by the ground or the unit's own model where GAME.EXE shows it
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Halo corners now kept at least HALO_LIFT above the ground under them, so a flat halo on a slope no longer sinks in. GAME.EXE's halo draw (0x4c7220.., 0x5151d0 wipes) toggles meshes shown/hidden via 0x412ff0; its depth state not yet found. Awaiting the user's look.
<!-- SECTION:NOTES:END -->
