---
id: TASK-296
title: The computer aims its Death Hand only at buildings, as GAME.EXE does
status: Done
assignee: []
created_date: '2026-12-07T01:48:00Z'
updated_date: '2026-12-07T03:07:00Z'
labels: []
dependencies: []
ordinal: 492000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
In ATStart the Harkonnen side's palace fires the Death Hand at the player's units. GAME.EXE's CAiPatternSpecialWeapon::DoResults (0x440020) picks, for the Death Hand (its weapon 0), only squares holding an object of type 2, a building (its threat from the per-kind building table, 0x43aca0); for the Hawk Strike and Chaos Lightning only type 1, a unit (threat with its rank's bonus, 0x43a260). With no building to aim at it does not fire ('No target in tile!').
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The computer's Death Hand aims only at its enemies' buildings and towers, and holds with none
- [x] #2 Its Hawk Strike and Chaos Lightning aim only at units
- [x] #3 A test covers it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Game::superweapon_target now aims the Death Hand only at an enemy's buildings and towers, and the Hawk Strike and Chaos Lightning only at units, as CAiPatternSpecialWeapon::DoResults picks squares (0x4400c4: weapon 0, the Death Hand, wants an object of type 2, a building; the others type 1, a unit). With nothing to aim at the computer holds its charge. In ATStart the player has only units until they build, so the Harkonnen palace no longer fires at them. Traced on the way: every computer side gets the special-weapon pattern; a superweapon charges with no money (Cost 0, no TechLevel; script sides have tech 9) while its side's power figure, 100 - 50 x used / made, is 50 or more (0x53d22e, 0x53ee90). Test: the_computers_death_hand_waits_for_a_building_to_aim_at.
<!-- SECTION:FINAL_SUMMARY:END -->
