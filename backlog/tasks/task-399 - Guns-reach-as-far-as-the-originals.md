---
id: TASK-399
title: Guns reach as far as the original's
status: In Progress
assignee: []
created_date: '2026-12-28T17:17:00Z'
updated_date: '2026-12-28T17:17:00Z'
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
- [ ] #1 Whether a gun reaches its target is told as 0x550950 tells it, for every gun
- [ ] #2 Missions and two-player battles still play through
<!-- AC:END -->
