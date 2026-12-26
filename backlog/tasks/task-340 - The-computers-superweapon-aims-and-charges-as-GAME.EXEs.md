---
id: TASK-340
title: The computer's superweapon aims and charges as GAME.EXE's
status: Done
assignee: []
created_date: '2026-12-21T08:17:00Z'
updated_date: '2026-12-21T08:21:00Z'
labels: []
dependencies: []
ordinal: 538000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
GAME.EXE's special-weapon pattern (0x43ffb0/0x440020) fires at the megatile (8x8 tiles) whose known enemies add up to the most AIThreat (grid 0x45f670, filter 0x45f7e0: only what the side sees until TicksUntilAISeesIntoShroud = 3000 updates), at its highest-threat building (Death Hand) or unit (others). Charging takes BuildTime times the side's build-time share (0x53c930). A side's power made is each building's PowerGenerated times its health share (0x53eb60).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The computer fires at the enemy thing of most AIThreat in the megatile of most known AIThreat, a building for the Death Hand and a unit for the others
- [x] #2 Before 3000 updates it knows only enemies its own see
- [x] #3 A side's superweapon charges in BuildTime times its build-time share
- [x] #4 Power made is scaled by each building's health
- [x] #5 Tests cover each
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
superweapon_target now follows GAME.EXE's special-weapon pattern (0x440020): sum each 8x8-tile megatile's known enemies' AIThreat (grid 0x45f670), pick the richest megatile holding something to aim at (a building for the Death Hand, a unit for the Hawk and the Chaos Lightning), and fire at its highest-threat one. Only things the rules give an AIThreat count, so the Death Hand aims only at turrets. Before ai.ini's TicksUntilAISeesIntoShroud (3000 updates) the side knows only what its own units see (0x45f7e0). The charge takes BuildTime times the side's build-time share (0x53c930). The palace-count factor at 0x53d31b scales the cost, which is 0, so it is not used. Power made is PowerGenerated times health over max health (0x53eb60). Tests: a_damaged_windtrap_makes_power_by_what_is_left_of_its_health, the_computer_knows_only_what_it_sees_until_it_sees_into_the_shroud, the_computers_superweapon_strikes_the_megatile_of_most_threat, and the adjusted Death Hand test.
<!-- SECTION:FINAL_SUMMARY:END -->
