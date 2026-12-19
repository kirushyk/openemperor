---
id: TASK-315
title: Rank chevrons laid over by their alpha
status: Done
assignee: []
created_date: '2026-12-07T18:29:00Z'
updated_date: '2026-12-19T12:16:00Z'
labels: []
dependencies: []
ordinal: 511000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
GAME.EXE loads !Veteran without @, so its picture is alpha-blended (0x41c931); render.rs draw_medals draws it added.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The chevrons are laid over what is behind them by their alpha
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
draw_medals now lays the chevrons over by their alpha (Vertex::pictured) when the halo script loads them without @, as GAME.EXE does for !Veteran; original::chevrons reports this from halo.over. The disc halo test asserts !Veteran is laid over.
<!-- SECTION:FINAL_SUMMARY:END -->
