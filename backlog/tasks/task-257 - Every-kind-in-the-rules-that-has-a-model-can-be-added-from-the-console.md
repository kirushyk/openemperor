---
id: TASK-257
title: Every kind in the rules that has a model can be added from the console
status: Done
assignee: []
created_date: '2026-12-02T05:02:00Z'
updated_date: '2026-12-02T05:05:00Z'
labels: []
dependencies: []
ordinal: 453000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The console's add knew only the kinds a map or script puts down. Add the rest of the rules' [UnitTypes] and [BuildingTypes] that have a model on the disc as extras, and let Tab offer the rules' own spellings of the kinds we have.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Every [UnitTypes] and [BuildingTypes] kind with a model on the disc, but for those that are not a thing to put down (refinery docks, superweapon missiles, worms, the storm), can be added, with the rules' figures and the disc's model
- [x] #2 Tab offers the rules' own names of the kinds we have, such as MCV, HKSmWindtrap and ATPalace
- [x] #3 A rules name is found whatever its case, as the rules write IMTANK and IMTank
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
19 more extras from the rules' [UnitTypes] and [BuildingTypes] with the rules' figures and the disc's models (ArtIni's Xaf): IMTank (Cannon, the Harkonnen assault tank's 80mm turret), IMAPC, ORGeneral, GUAdvisor, CubScout, IMDropShip, TLINFlyer, StuntFrigate, Frigate; the village houses HKINStepHouse, HKINRockHouse, HKINPyramid, HKINHexhouse, HKINHammock, ORINOuthouse, ORINSnakehouse, ATINEagleHouse, and Ship and AKINSilo, with their Occupy and debris. A view range the rules leave out (the dropship, the frigate) is 4. Extras are found by name in any case. rules_names also takes the rules' sections' names for ours (MCV, HKSmWindtrap, ATPalace...). Left out: INGUCyclopseHouse, GUWormCatcher, PenguinRock (no model); refinery docks (the refinery's pads) and the superweapon missiles; SmallWorm, BigWorm and StormUnit (not selectable, cannot die: behaviour we do not have).
<!-- SECTION:FINAL_SUMMARY:END -->
