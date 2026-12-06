---
id: TASK-280
title: Reinforcements as GAME.EXE brings them
status: To Do
assignee: []
created_date: '2026-12-06T04:39:00Z'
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
- [ ] #1 In a territory battle each side gets reinforcements worth the rules' values at the rules' intervals, brought in at its entrance
- [ ] #2 The approach and arrival are announced, and the sidebar shows the time to the next
- [ ] #3 SetReinforcements turns a side's reinforcements on or off
- [ ] #4 Tests cover timing, worth and SetReinforcements
<!-- AC:END -->
