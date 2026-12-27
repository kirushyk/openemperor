---
id: TASK-384
title: Let a building go up in the open ground of another's plan
status: In Progress
assignee: []
created_date: '2026-12-27T10:19:00Z'
updated_date: '2026-12-27T10:19:00Z'
labels: []
dependencies: []
ordinal: 582000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A construction yard's Occupy rows leave n squares beside its front, where the original lets a windtrap go up closer to it. Ours blocks a building's whole rectangle. GAME.EXE marks only a building's own squares and those it keeps clear (0x485e1e, 0x485e78).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A windtrap can go up in a construction yard's open squares, not on its solid or kept-clear ones
- [ ] #2 A test covers it
- [ ] #3 docs/units.md and docs/game-exe.md say so
<!-- AC:END -->
