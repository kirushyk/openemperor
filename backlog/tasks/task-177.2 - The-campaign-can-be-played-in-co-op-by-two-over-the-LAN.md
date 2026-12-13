---
id: TASK-177.2
title: The campaign can be played in co-op by two over the LAN
status: Done
assignee: []
created_date: '2026-12-13T10:33:00Z'
updated_date: '2026-12-13T12:03:00Z'
labels: []
dependencies: []
parent_task_id: TASK-177
ordinal: 525000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
As GAME.EXE's co-op campaign: one hosts, both play the same house, the second's side being the scripts' second human side.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A co-op campaign can be hosted and joined from the LAN lobby, with its house and difficulty chosen
- [x] #2 Both players go through the campaign's map and screens together, as the original has them
- [x] #3 In its battles each commands a side of their own, allied, and the scripts know the second side as the original's do
- [x] #4 An automated test has two players join a co-op campaign and fight its first mission in step
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Hosted from the lobby as Host Co-op. Both go through the campaign by Steps in the host's order, and fight its battles in lockstep as owners 0 and 2, allied; F2 and F15 tell scripts of the second. Tests: two_play_a_campaign_together..., and battles_of_the_disc_stay_in_step (ignored, needs the disc) runs every mission for two for a minute of battle.
<!-- SECTION:FINAL_SUMMARY:END -->
