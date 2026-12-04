---
id: TASK-271
title: >-
  AI builds turrets near its construction yard and at the edges of its rock
  upland
status: Done
assignee: []
created_date: '2026-12-03T23:32:00Z'
updated_date: '2026-12-04T00:14:00Z'
labels: []
dependencies: []
ordinal: 467000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: make the AI build turrets and battle towers near its construction yard and at the very edges of the rock upland.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The AI places its turrets and towers near its construction yard and along the edges of the rock it stands on
- [x] #2 A test checks where its turrets go on a map with an upland
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
strategy::spot_for places an opponent's first pair of towers by its yard, nearest ring first, and later towers at the nearest spot within EDGE (2) squares of where its rock ends (cliff or sand), falling back to the yard if there is none. The later pair comes after the hangar and helipad in the build order: putting the second tower at the edge at once took a cramped corner base's hangar room, so the edge waits. Test on a 40-square plateau.
<!-- SECTION:FINAL_SUMMARY:END -->
