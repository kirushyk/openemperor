---
id: TASK-398
title: Aircraft fly at the original's height
status: In Progress
assignee: []
created_date: '2026-12-28T15:55:00Z'
updated_date: '2026-12-28T19:49:00Z'
labels: []
dependencies: []
ordinal: 596000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
GAME.EXE keeps what flies at 450 (0x5c4e44, 0x441fb0), over the map's level whatever the ground is; ours at CRUISE_ALTITUDE 181 over the ground below. Check what hangs on it: ranges, landing, carryalls' cables, the camera, the shadows.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Aircraft fly, climb and come down between the heights GAME.EXE's do
- [ ] #2 Landing, carrying and shooting at aircraft still work at that height
- [ ] #3 Carryalls come down on what they take and leave, with no winch or cables, as GAME.EXE's do
<!-- AC:END -->
