---
id: TASK-391
title: Find in GAME.EXE how carryalls and air drones circle and compare ours
status: Done
assignee: []
created_date: '2026-12-27T15:52:00Z'
updated_date: '2026-12-27T22:32:00Z'
labels: []
dependencies: []
ordinal: 589000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Once TASK-380 to TASK-390 are finished, tested and pushed: find the exact code in GAME.EXE that makes carryals and air drones fly in circles, and analyse it against ours.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The code that makes them circle is found in GAME.EXE, with its addresses and figures, and written in docs/game-exe.md
- [x] #2 What ours does otherwise is listed
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Found: 0x441ce0 circles, 0x442030 flies on, 0x4434aa wanders, 0x441bc0 and 0x443f10 keep fliers apart. docs/game-exe.md has it, with a table of what ours does otherwise: mostly that the original circles at a quarter of its speed and rises over others instead of turning aside.
<!-- SECTION:FINAL_SUMMARY:END -->
