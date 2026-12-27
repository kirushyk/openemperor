---
id: TASK-390
title: Walk round a small obstacle instead of pushing against it
status: In Progress
assignee: []
created_date: '2026-12-27T10:29:00Z'
updated_date: '2026-12-27T22:32:00Z'
labels: []
dependencies: []
ordinal: 588000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
In the tutorial a soldier sent across the rock came up against a small boulder and kept walking at it, though the way round is open on every side.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The cause is found and named
- [x] #2 A soldier or a machine sent past a small obstacle goes round it, from every side
- [x] #3 A test covers it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The look along a line skipped its first and last 34 units, wide enough to hide a rock one square wide: with one right by him or by where he goes, a soldier took the straight way and pushed against it. The ground right on the line now counts all along, only the room beside it is let off at the ends, and a route's first point is not taken through what it starts beside. The test walks a soldier past a one-square rock from every side; 92 of its ways failed before.
<!-- SECTION:FINAL_SUMMARY:END -->
