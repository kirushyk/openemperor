---
id: TASK-368
title: Units find their way round what is in their way instead of pressing against it
status: Done
assignee: []
created_date: '2026-12-24T11:52:00Z'
updated_date: '2026-12-24T12:21:00Z'
labels: []
dependencies: []
ordinal: 566000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Units on the ground still get stuck: they head straight at what blocks them and miss easy detours round standing units, buildings and cliffs.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A unit whose straight way is blocked by standing units, buildings or cliffs takes a detour when there is one, without first pressing against them
- [x] #2 A unit that starts right beside what is in its way goes round it
- [x] #3 Where standing units close off the only way, a unit still follows the land's route rather than heading straight at a cliff
- [x] #4 Tests cover each of these, and a seeded comparison over real maps shows more units arriving, no slower
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Routes: standing units are passable at a cost and buildings are measured by their real squares, so a route always follows the land; with no way at all a unit goes as near as it can and stops. Steering passes what stands still on the side the route has it, not always on the right, which used to press units into buildings. A side's idle units step aside for a friend whose only way leads through them. Stalled units go round others who are stalled. A long leg leading away from the goal no longer counts as getting nowhere. Seeded comparison, before and after: 48 bases, soldiers 341 to 384 of 384 arriving, vehicles 374 to 384 of 384; six real maps, 2158 to 2160 of 2160, no slower. Five new tests in units.rs. The network version is raised to 3, as battles run differently. Two tests in game.rs no longer assume the way a tank first turns, or that a refinery outlives the battle. Not checked by eye in the running game.
<!-- SECTION:FINAL_SUMMARY:END -->
