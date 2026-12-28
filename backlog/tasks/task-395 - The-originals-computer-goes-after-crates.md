---
id: TASK-395
title: The original's computer goes after crates
status: Done
assignee: []
created_date: '2026-12-28T13:23:00Z'
updated_date: '2026-12-28T15:46:00Z'
labels: []
dependencies: []
ordinal: 593000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
In a skirmish GAME.EXE's computer sends one unit of the object set 'fast' after a crate it can see (0x4504f0, tactic built at 0x4506e0): it needs ten things of its own, takes a chance of difficulty/350 each time it looks, and passes over a crate one of its tactics goes to within eight squares of already. See docs/game-exe.md, Crates.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The original's computer sends a fast unit after a crate as often as GAME.EXE's does,Two of its units do not go for the same crate
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The original's computer sends one unit of the set fast after a crate, by GAME.EXE's chance and with ten things of its own, and no second one within eight squares of it. It goes after any crate, where the original's has to see it. Played through all missions and the two-player test.
<!-- SECTION:FINAL_SUMMARY:END -->
