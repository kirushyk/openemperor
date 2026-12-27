---
id: TASK-382
title: Show the whole ring behind the loading popup
status: Done
assignee: []
created_date: '2026-12-27T10:11:00Z'
updated_date: '2026-12-27T22:32:00Z'
labels: []
dependencies: []
ordinal: 580000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The left half of the ring behind the popup a battle loads under is missing: PROGRESS.XBF paints it with !emprings1_128.tga, whose alpha is 0 everywhere, and we weigh it by that. GAME.EXE loads every model's picture through 0x54b7b0 (hooked at 0x4d6a37), which adds one whose name has no @ whole, its alpha aside.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Both halves of the ring show on the loading screen
- [x] #2 Other menu scenes and cursors look as before
- [x] #3 A test covers it
- [x] #4 docs/game-exe.md says how models' pictures are loaded and blended
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The left half's picture has an alpha of nothing throughout, which we took as see-through; GAME.EXE gives a painted picture's alpha no say there. Both halves show; the disc test of the popup checks it; docs/game-exe.md tells how pictures are loaded and blended.
<!-- SECTION:FINAL_SUMMARY:END -->
