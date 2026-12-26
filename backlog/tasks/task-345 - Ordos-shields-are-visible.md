---
id: TASK-345
title: Ordos shields are visible
status: Done
assignee: []
created_date: '2026-12-21T19:38:00Z'
updated_date: '2026-12-21T19:49:00Z'
labels: []
dependencies: []
ordinal: 543000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: Ordos shields are visible.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 It is as GAME.EXE does it, by its rules and disassembly
- [x] #2 Tests cover it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Ordos machines' models (laser tank, APC, deviator) have a ?{SHIELD} part, textured !%ENGshield.tga; GAME.EXE shows it while the unit's shield is up (0x4f9792, bit 0 of the unit's flags, set by the self-repair at 0x4c27d0 when the shield is whole again). We left it out as a part waiting on a condition; now it glows while Unit::shield_is_up. Disc test: an_ordos_laser_tank_on_the_disc_shows_its_shield_while_it_is_up.
<!-- SECTION:FINAL_SUMMARY:END -->
