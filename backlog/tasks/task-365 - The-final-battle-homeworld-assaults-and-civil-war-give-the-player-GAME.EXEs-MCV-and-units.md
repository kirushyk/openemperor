---
id: TASK-365
title: >-
  The final battle, homeworld assaults and civil war give the player GAME.EXE's
  MCV and units
status: Done
assignee: []
created_date: '2026-12-23T15:43:00Z'
updated_date: '2026-12-23T15:50:00Z'
labels: []
dependencies: []
ordinal: 563000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: in the final mission we lack an MCV. GAME.EXE's set-up of the battles past the territories (0x490f30, settings by phase at 0x495fc0) gives the human's side an MCV and starting units in phases 12 (homeworld assault), 13 (final) and 14 and 15 (civil war), none in 0, 10 and 11, and the computer's side none in any. Ours gave them only in territory battles.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The final battle, the homeworld assaults and both civil war battles start the player with an MCV and units of their house
- [x] #2 The first battle, the Heighliner's and the home defence give nothing but what their scripts do
- [x] #3 The computer's side is given none in any of them
- [x] #4 Tests cover each
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
given_forces() says who gets starting forces in a battle past the territories, by GAME.EXE's per-phase settings (0x495fc0); fight() passes them to add_starting_forces, which now takes (owner, house) pairs. Checked on the disc's maps: the player's MCV stands by their start in the final battle, homeworld assaults and civil war battles of all three houses, and in no other. In co-op the second player is given them too, except in the Gunseng civil war battle.
<!-- SECTION:FINAL_SUMMARY:END -->
