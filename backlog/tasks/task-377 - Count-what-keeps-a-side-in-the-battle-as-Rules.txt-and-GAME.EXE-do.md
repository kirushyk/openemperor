---
id: TASK-377
title: Count what keeps a side in the battle as Rules.txt and GAME.EXE do
status: Done
assignee: []
created_date: '2026-12-26T21:49:00Z'
updated_date: '2026-12-26T22:07:00Z'
labels: []
dependencies: []
ordinal: 575000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A side with only harvesters, carryalls, scouts and the like left still stands in ours. The rules' ExcludeFromSkirmishLose and ExcludeFromCampaignLose say what does not count, and GAME.EXE 0x57aa80 how: in a skirmish any unit or building without the first keeps its side; in a campaign's battle for a territory only a building without the second, or an MCV; in a scripted mission only its script decides. All a beaten side has left dies with it (0x53b4c0).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 In a skirmish a side with nothing left but kinds the rules mark ExcludeFromSkirmishLose is beaten
- [x] #2 In a battle for a territory a side with neither a building that counts nor an MCV is beaten, whatever else it has
- [x] #3 A scripted mission is won or lost by its script alone, whose NormalConditionLose asks by the campaign's rule
- [x] #4 All a beaten side has left, units and buildings, dies with it
- [x] #5 Tests cover it, and docs/game-exe.md says how the original does it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Role::counts_for_losing now follows ExcludeFromSkirmishLose; Role::counts_for_losing_in_campaign is GAME.EXE's campaign rule, a building not excluded or an MCV, used in battles for a territory and by NormalConditionLose. Other scripted missions end by their script alone (Game::script_decides): the first missions, say, send more units once the player has none. All a beaten side has left dies, not only its buildings. By that rule the enemy of a territory's battle would lose at once, as we gave it only units: GAME.EXE's construction manager (0x42e9b0) puts down a built construction yard for a computer side with neither yard nor MCV, which earlier notes (TASK-241, TASK-291, TASK-309) had missed, so add_starting_forces does too, unless a kept one comes back. Checked with --try-missions over all 156 missions. render::original::scratch_measure::measure failed before this and still does. Tests: what_the_rules_leave_out_keeps_no_side_in_a_skirmish_and_dies_with_it, a_side_in_a_territorys_battle_stands_by_its_buildings_and_mcv_alone, and the campaign tests changed to suit.
<!-- SECTION:FINAL_SUMMARY:END -->
