---
id: TASK-324
title: An engineer sent into its own side's building mends it fully
status: Done
assignee: []
created_date: '2026-12-08T00:15:00Z'
updated_date: '2026-12-08T04:55:00Z'
labels: []
dependencies: []
ordinal: 520000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
GAME.EXE's engineer (0x568b45): at a building of its own side it sets the building's health to its full (vtable 0x194) and is gone, as it is after a capture. Ours only goes into enemy buildings.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 An engineer sent at its own damaged building goes in, is gone, and the building is at full health, with a cursor for it
- [x] #2 A test covers it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Engineers sent at a damaged building of their own side go into it and are gone, and it is at full health, as GAME.EXE's engineer does (0x568b45, same side → vtable 0x194). Unit::can_mend (same CanBeEngineered list as capture, own side, damaged) and can_go_into (capture or mend) are used by the chase, the skirting, enter_buildings and the enter cursor. Tests: units an_engineer_sent_into_its_own_damaged_building_mends_it_fully_and_is_gone, game an_engineer_sent_into_its_own_damaged_building_mends_it_under_the_enter_cursor.
<!-- SECTION:FINAL_SUMMARY:END -->
