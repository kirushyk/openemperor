---
id: TASK-386
title: Stand the last battle's buildings where the original stands them
status: Done
assignee: []
created_date: '2026-12-27T10:26:00Z'
updated_date: '2026-12-28T08:13:00Z'
labels: []
dependencies: []
ordinal: 584000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
In The Last Battle (ATENDMission) the worm's head stands off its body, the Tleilaxu towers stand off the rock's edge the other way, and the player's starport stands on sand. Find how GAME.EXE places what a script or a map makes (NewObject and its like) by size and facing, and do the same.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 How GAME.EXE places them is found and in docs/game-exe.md
- [x] #2 The head joins its body, the towers and the starport stand on rock
- [x] #3 The worm's head shows its outside
- [x] #4 Tests cover it and the missions run as before
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
How GAME.EXE stands what a map, a script and a factory make is in docs/game-exe.md, and ours does the same. On the screen the last battle's head joins its body and shows its outside, and the starport and the Tleilaxu buildings stand on rock. All missions end as before with both opponents.
<!-- SECTION:FINAL_SUMMARY:END -->
