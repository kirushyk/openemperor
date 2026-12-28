---
id: TASK-396
title: Show and sound a unit's promotion as the original
status: Done
assignee: []
created_date: '2026-12-28T13:23:00Z'
updated_date: '2026-12-28T17:12:00Z'
labels: []
dependencies: []
ordinal: 594000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
GAME.EXE raises a unit's level with the explosion VetLevelFX and the sound VeteranUpgrade (0x4c3640). Ours shows them only for a promotion found in a crate.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A unit reaching a level in battle plays VetLevelFX and VeteranUpgrade when GAME.EXE's does
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A unit whose score reaches a level sounds VeteranUpgrade, whosever it is, and shows VetLevelFX 10 over its RoofHeight, going along with it; a level a script gives is not shown. Explosions with FaceCamera turn to the camera. Passed the project's tests, all missions as before and the two-player test; not yet looked at on the screen, which was locked.
<!-- SECTION:FINAL_SUMMARY:END -->
