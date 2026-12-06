---
id: TASK-280
title: Reinforcements as GAME.EXE brings them
status: Done
assignee: []
created_date: '2026-12-06T04:39:00Z'
updated_date: '2026-12-06T05:05:00Z'
labels: []
dependencies: []
ordinal: 476000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
CReinforcements (0x60e264) brings each side reinforcements during a territory battle: the rules' UnitValueInitialReinforcements and UnitValueSubsequentReinforcements, every TicksBetweenReinforcements (+/- TicksBetweenReinforcementsVariation), with ReinforceApp(New) spoken TicksBeforeReinforcementsForMessage ahead and ReinforceArr(New) on arrival, the sidebar's ReinforcementTimer counting down; they come in at the side's entrance and drive to its home ('Side %d has no home pos for reinforcements to go to!'). Scripts' SetReinforcements switches a side's on or off. See TASK-172, TASK-173, TASK-149.4.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 In a territory battle each side gets reinforcements worth the rules' values at the rules' intervals, brought in at its entrance
- [x] #2 The approach and arrival are announced, and the sidebar shows the time to the next
- [x] #3 SetReinforcements turns a side's reinforcements on or off
- [x] #4 Tests cover timing, worth and SetReinforcements
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
GAME.EXE's CReinforcements (0x522bf0, 0x522d40, 0x522fd0) followed: in a battle for a territory each side has a stream of reinforcements from every territory next to it that its house holds. The first from each comes 5250 + up to 1500 + 100 ticks in, then every 6600 + up to 600 (drawn once per territory) + up to 100 ticks; the first a side gets is worth 20, every later one 10, times the share in hundredths that SetReinforcements (F92) sets (100 by default). Units are bought as the starting forces are (ReinforcementValue up to tech). The player's come in at its start, the entrance from the attacking territory, and drive to its base; the enemy's at the entrance nearest its start. For the player, ReinforceApp (ui-g158) and 'Reinforcements are approaching from %s' are given 100 ticks ahead, and 'have arrived' (ui-g160) with ReinforceArrNew on arrival; 'Next reinforcements arrive in m:ss' is drawn at the foot of the screen, between 26% and 86% of its width, as GAME.EXE places it. Saved with the battle. Not followed: GAME.EXE's camera jump to where they arrive, and which home position the original drives them to (ours: the player's base start, the enemy's start).
<!-- SECTION:FINAL_SUMMARY:END -->
