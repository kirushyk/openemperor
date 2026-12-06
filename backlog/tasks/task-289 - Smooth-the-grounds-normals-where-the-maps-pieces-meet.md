---
id: TASK-289
title: Smooth the ground's normals where the map's pieces meet
status: Done
assignee: []
created_date: '2026-12-06T21:28:00Z'
updated_date: '2026-12-06T21:28:00Z'
labels: []
dependencies: []
ordinal: 485000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Slopes showed edges and a line where a slope meets a rock upland: each piece of test.xbf has its own vertex normals, so corners at one point had different normals (one upright, its neighbour leaning).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Ground corners within 0.01 of each other share the average of their normals, across pieces
- [x] #2 The sea's surface keeps its own normals
- [x] #3 A test covers corners of two pieces a hair apart
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
original::smooth welds the land's ground corners (seam gaps on the disc are under 0.0025) and gives each the average of the normals there; called from read_land once per map.
<!-- SECTION:FINAL_SUMMARY:END -->
