---
id: TASK-394
title: Storms close territories on the campaign's map
status: To Do
assignee: []
created_date: '2026-12-28T13:05:00Z'
labels: []
dependencies: []
ordinal: 592000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
GAME.EXE's campaign draws storms at each round (0x497000) that close enemy territories to attack, with the Stormwarning briefing (0x491ec7). In phase 1 one bordering territory of each enemy, the first with no minor house; in phases 2 and 3 one by chance, and another if there are more than three. See docs/game-exe.md, Sandstorms.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Territories with a storm cannot be attacked that round, and the map says so
- [ ] #2 A test covers which are drawn in each phase
- [ ] #3 Two who play the campaign together have the same storms
<!-- AC:END -->
