---
id: TASK-382
title: Show the whole ring behind the loading popup
status: In Progress
assignee: []
created_date: '2026-12-27T10:11:00Z'
updated_date: '2026-12-27T10:11:00Z'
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
- [ ] #1 Both halves of the ring show on the loading screen
- [ ] #2 Other menu scenes and cursors look as before
- [ ] #3 A test covers it
- [ ] #4 docs/game-exe.md says how models' pictures are loaded and blended
<!-- AC:END -->
