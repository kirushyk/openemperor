---
id: TASK-214
title: Harvesters dock without needing room beyond the refinery
status: Done
assignee: []
created_date: '2026-11-27T19:45:00Z'
updated_date: '2026-11-27T19:57:00Z'
labels: []
dependencies: []
ordinal: 409000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Harvesters need too much space to get onto a refinery pad; nearby buildings block them.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A harvester backs onto each pad of a refinery with buildings standing right beside its plot
- [x] #2 A test covers it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The approach spot was 135.8 out along each pad, two squares beside the refinery for the side pads, and the side docks (135.5 across, from the pad lights) left a harvester 7 over the plot's edge. Now: refinery_docks pulls side docks in so a harvester fits inside the 11-square plot (128 across, the rules' side DeployTile column), refinery_pad_fronts caps the approach and drive-off spot to the plot plus the Occupy's kept-clear rows, the AT/HK/OR refineries' Occupy has its three s rows again and cell_is_free keeps other buildings off them. Test harvesters_get_onto_every_pad_of_a_refinery_with_buildings_right_beside_it.
<!-- SECTION:FINAL_SUMMARY:END -->
