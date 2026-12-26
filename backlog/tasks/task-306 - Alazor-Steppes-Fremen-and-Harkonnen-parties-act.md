---
id: TASK-306
title: Alazor Steppe's Fremen and Harkonnen parties act
status: In Progress
assignee: []
created_date: '2026-12-07T15:05:00Z'
updated_date: '2026-12-21T08:34:00Z'
labels: []
dependencies: []
ordinal: 502000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: in Attack Alazor Steppe (Atreides) the Fremen and the enemy Harkonnen parties appear but do nothing.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The parties do what the script and GAME.EXE's AI make them do
- [x] #2 Headless battles still won
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Ran ATP1M6FR headlessly with the real disc. Script: after the camp falls, v15 Fremen arrive at the player's entrance with SideAIAggressive(v15), and 8 HKLightInf are given to GetEnemySide at its entrance. 1) GAME.EXE's SideAIAggressive (0x4f22f8) gives a script side an AI if it has none, then the attack mission command with no side named (0x428700 -> 0x44ebd0, command 6, target -1): any enemy. Ours sent the side after the player only, so the Fremen, the player's friends, found nothing and stood. Fixed: hunt() now goes after any enemy (ANY_ENEMY). The Fremen now cross the map, wipe out the enemy and the battle is won. Test a_side_of_the_players_friends_told_to_be_aggressive_goes_after_its_own_enemies. 2) GetEnemySide's side has its AI from the start (0x47e9e0 -> 0x4284d0), so what the script gives it is no longer held while its computer runs. Test what_a_script_gives_the_enemy_joins_its_army_while_its_computer_runs. The HK party still stands: that enemy has no buildings, and Strategy::think does nothing without a base. GAME.EXE's tactics attack without one; that is TASK-159 (the original's AI tactics). try-missions: every Atreides, Harkonnen and Ordos battle still won.
<!-- SECTION:NOTES:END -->
