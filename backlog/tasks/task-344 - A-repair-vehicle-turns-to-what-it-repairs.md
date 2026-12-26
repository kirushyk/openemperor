---
id: TASK-344
title: A repair vehicle turns to what it repairs
status: Done
assignee: []
created_date: '2026-12-21T19:38:00Z'
updated_date: '2026-12-21T19:49:00Z'
labels: []
dependencies: []
ordinal: 542000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: A repair vehicle turns to what it repairs.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 It is as GAME.EXE does it, by its rules and disassembly
- [x] #2 Tests cover it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The repair vehicle (no turret in its rules) now turns its body onto what it mends before its beam fires, as every turretless shooter does (weapons::must_turn_to_fire). Test: a_repair_vehicle_turns_to_face_what_it_mends.
<!-- SECTION:FINAL_SUMMARY:END -->
