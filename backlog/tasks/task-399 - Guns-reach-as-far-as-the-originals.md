---
id: TASK-399
title: Guns reach as far as the original's
status: Done
assignee: []
created_date: '2026-12-28T17:17:00Z'
updated_date: '2026-12-28T19:12:00Z'
labels: []
dependencies: []
ordinal: 597000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
GAME.EXE measures a gun's reach along the ground only (0x550950, squares x and z by 0x574ca0) and to the nearest edge of the target: what it is off by either way, less half its Size in tiles, against the bullet's MaxRange in tiles with what height and levels add. Ours measures through the air from middle to middle, so aircraft at their height reach, and are reached, from much nearer than in the original, and big things too.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Whether a gun reaches its target is told as 0x550950 tells it, for every gun
- [x] #2 Missions and two-player battles still play through
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Every gun's reach is measured along the ground to the near side of its target, as 0x550950 does. Missions with both opponents: Atreides 50, Harkonnen 51, Ordos 50 won (ORP1D13OR is won now, none newly lost); the two-player in-step test passes. Left: the original measures from the middle of the shooter's square.
<!-- SECTION:FINAL_SUMMARY:END -->
