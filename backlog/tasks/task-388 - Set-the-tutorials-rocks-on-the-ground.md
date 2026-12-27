---
id: TASK-388
title: Set the tutorial's rocks on the ground
status: Done
assignee: []
created_date: '2026-12-27T10:27:00Z'
updated_date: '2026-12-27T22:02:00Z'
labels: []
dependencies: []
ordinal: 586000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
In the tutorial the rocks in the corner near the player's start look as if they hung above the ground, some as black shapes. Check where they are put and which faces are drawn.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The cause is found and named
- [x] #2 The rocks stand on the ground, as the map's file has them
- [x] #3 A test covers it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The rocks were placed right; the fade to black at the map's edge darkened their near halves by themselves against lit ground, so they seemed to float. Terrain::edge_light now lights what stands up as the ground behind it. Test in battlefield.rs; seen on screen in the tutorial.
<!-- SECTION:FINAL_SUMMARY:END -->
