---
id: TASK-219
title: Idle friendly units give way to a harvester on its way to a refinery
status: Done
assignee: []
created_date: '2026-11-27T19:59:00Z'
updated_date: '2026-11-27T19:59:00Z'
labels: []
dependencies: []
ordinal: 414000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Units of a harvester's owner standing idle in its way to a refinery, and onto its pad, step aside to let it by.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Idle ground units of the owner within 8 squares ahead, in the harvester's way to its pad, step off it to the nearer side
- [x] #2 A harvester gets onto its pad through tanks standing on every pad and in front of each, without touching them
- [x] #3 Tests pass
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
make_way_for_harvesters in units.rs runs at the end of tend_harvesters. For each harvester going to its pad (ToPad, Turning, Backing) or moving back to a refinery (Returning), the owner's idle ground units within GIVE_WAY_AHEAD (8 squares) whose distance to its way is under the two radii plus half AVOID_MARGIN get a new destination just clear of the way, on their own side, or on the other side if theirs cannot be entered. Our own design: no give-way routine was found in GAME.EXE.
<!-- SECTION:FINAL_SUMMARY:END -->
