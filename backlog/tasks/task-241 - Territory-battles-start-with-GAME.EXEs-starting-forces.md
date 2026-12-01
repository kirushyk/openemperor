---
id: TASK-241
title: Territory battles start with GAME.EXE's starting forces
status: Done
assignee: []
created_date: '2026-12-01T02:56:00Z'
updated_date: '2026-12-01T02:56:00Z'
labels: []
dependencies: []
ordinal: 437000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
GAME.EXE's CreateGame and AddStartingUnitsToWorld (0x490260, 0x47e5b1, 0x47e9e0, 0x4812b0) give the player's side (side flag +0x4a, set for the human's slot whether attacking or defending) an MCV and random units of its house up to its tech level (campaign tech +1, capped at 8) worth UnitValueAttacker (20), each at its ReinforcementValue, and the enemy's side units worth UnitValueDefender (5). Jump missions (0x490ea5 passes the no-starting-units flag) get none. Ours gave only what the script puts down, so many territory battles had no MCV.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A territory battle, attacked or defended, gives the player an MCV and units worth 20 of its house and tech
- [x] #2 The enemy's side gets units worth 5
- [x] #3 Tests cover both
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Not done: GAME.EXE takes one off the AI side's tech level at difficulty 1 or 2 (campaign difficulty is not modelled); the player enters at the entrance toward the territory attacked from, we use the map's Default point as GetSidePosition does; the AI side's Free Unit Team.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
fight() clears the battle, adds the starting forces (units::starting_units buys them by STARTING_UNITS from the rules), then runs the script's first update. Bilar Slopes (ATP1M7FR) now opens with an MCV, the script's 4 Mongooses and ~20 points of Trikes/Snipers/infantry.
<!-- SECTION:FINAL_SUMMARY:END -->
