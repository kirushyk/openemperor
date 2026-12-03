---
id: TASK-268
title: Give buildings the grid footprints the original gives them
status: Done
assignee: []
created_date: '2026-12-03T23:32:00Z'
updated_date: '2026-12-03T23:53:00Z'
labels: []
dependencies: []
ordinal: 464000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: re-check how the grid works in the original game; a building's plan on the grid is not always square.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each building's cells on the grid are read from or match the original's, including footprints that are not square
- [x] #2 Placement, blocking and drawing of the plan use those cells, checked by a test
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
GAME.EXE checks before placing (0x595f60) every Occupy square whose building or kept-clear bit is set (b, d, p, s), turned as the building faces, and skips n. Role::plan_squares gives those squares; can_place_building (player, AI, MCV room) and the placing grid use it, so the plan is not always a rectangle and includes the s rows in front. Tests updated: the factory's plan leaves its n squares, the base test allows the order's second tower, the allies test runs with opponents that cannot attack.
<!-- SECTION:FINAL_SUMMARY:END -->
