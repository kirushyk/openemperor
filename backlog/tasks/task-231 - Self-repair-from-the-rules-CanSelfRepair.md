---
id: TASK-231
title: Self-repair from the rules' CanSelfRepair
status: Done
assignee: []
created_date: '2026-11-29T18:37:00Z'
updated_date: '2026-11-29T18:37:00Z'
labels: []
dependencies: []
ordinal: 427000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The rules give CanSelfRepair = 1 per update from the first to every Ordos machine (laser tank, dust scout, APC, Kobra, EITS, deviator, ORADVCarryall), the Ix projector and infiltrator, the leech and the NIAB tank; GAME.EXE adds it to health each update (0x4c27d1).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each of those mends 1 health an update from the first, and no other unit does without its levels
- [x] #2 Tests cover it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Unit::self_repair gives SELF_REPAIR (1 an update) to those roles, the advanced carryall only for Ordos; ORADP's is commented out in its rules. Committed in dc578a9.
<!-- SECTION:FINAL_SUMMARY:END -->
