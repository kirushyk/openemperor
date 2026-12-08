---
id: TASK-322
title: Harvester under attack is announced
status: Done
assignee: []
created_date: '2026-12-07T20:33:00Z'
updated_date: '2026-12-08T04:24:00Z'
labels: []
dependencies: []
ordinal: 518000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: add the sound that a harvester is under attack.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A harvester under attack plays the original's announcement, as often as GAME.EXE does
- [x] #2 A test covers it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
We had the alert, but on UI-G004, the line UI_Comp.txt gives the houses' ATHarvAttack/HKHarvAttack/ORHarvAttack ("Spice harvester under attack"). The harvester's rules give AlertString IngameMessages HarvAttack, which UI_Comp.txt plays as UI-G186 ("Harvester under attack!"), with AlertTimeOut 300 updates (12 s at 25/s, was 20 s). It now plays UI-G186, no more often than that, and writes the strings' line in the chat. Test: a_harvester_hit_is_announced_and_written_once_in_its_alerts_time_out.
<!-- SECTION:FINAL_SUMMARY:END -->
