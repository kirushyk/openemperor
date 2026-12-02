---
id: TASK-258
title: The Ix and Guild refineries take harvesters' loads
status: Done
assignee: []
created_date: '2026-12-02T05:06:00Z'
updated_date: '2026-12-02T05:09:00Z'
labels: []
dependencies: []
ordinal: 454000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The rules make IXRefinery and GURefinery refineries (Refinery = true, Group = Refinery, GetUnitWhenBuilt = Harvester), but we had them as extras that only stand there, so harvesters never went to them.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A harvester empties its load at its owner's Ix or Guild refinery as at a house refinery
- [x] #2 The Ix refinery's pad is where the Atreides refinery's middle one is, its model being that building without its pads; the Guild refinery's is its model's one apron
- [x] #3 Each has its middle pad only, as neither can be upgraded
- [x] #4 One put down brings its harvester as the rules' GetUnitWhenBuilt says, unless a script put it down
- [x] #5 A loaded harvester can be sent to one by clicking it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Role::is_refinery: ours, and the extras IXRefinery and GURefinery. Harvesters find their owner's docks (is_refinery_of, the approaches others keep clear) at any of them; a click with a loaded harvester sends it there; one put down brings its harvester, one a script puts down none. Pads: the Ix refinery's model is the Atreides refinery without its pads, so it docks as the Atreides one does; the Guild's model has one apron, at (1.5, 44.6), its rules' side DeployTiles lying off its 7 squares, so it has that pad only, its harvester standing as far out as on a house refinery's middle pad (GUILD_DOCK, our measure). Both work their middle pad only, never being upgraded. Not done: the Ix model's pad animations (they move nothing), drawing a pad under the Ix refinery's harvester, and the computer counting these refineries in its economy. Clicking one with a harvester goes through the same check as ours, not tested on its own.
<!-- SECTION:FINAL_SUMMARY:END -->
