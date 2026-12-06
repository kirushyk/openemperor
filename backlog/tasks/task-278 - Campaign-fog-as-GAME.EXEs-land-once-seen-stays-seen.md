---
id: TASK-278
title: 'Campaign fog as GAME.EXE''s: land once seen stays seen'
status: To Do
assignee: []
created_date: '2026-12-06T04:39:00Z'
labels: []
dependencies: []
ordinal: 474000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
GAME.EXE regrows its shroud (every FogRegrowRate = 10 ticks, 0x4e61c0) only while the game setting at [0x7c86dc]+0x4a is on; only the skirmish setup, multiplayer and loading a save set it (0x535960 called from 0x5840c5, 0x47c65d, 0x47d349, 0x4dcadf, 0x5098e2), so in the campaign and the tutorial nothing seen is ever shrouded again. Ours dims land not in sight and hides enemies there in every battle.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Outside a skirmish with fog of war, land once uncovered stays fully in view, enemies there included
- [ ] #2 Unexplored land stays black until seen; scripts' shroud functions still work
- [ ] #3 A skirmish with fog of war keeps its fog
- [ ] #4 Tests cover both
<!-- AC:END -->
