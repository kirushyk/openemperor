---
id: TASK-70
title: The original's scaffolding when a building goes up
status: Done
assignee: []
created_date: '2026-11-18T16:25:00Z'
updated_date: '2026-12-07T16:34:00Z'
labels: []
dependencies: []
ordinal: 70000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Buildings deploying should show the original's scaffolding animation.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A building being put down shows the disc's scaffolding as the original does
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
GAME.EXE building.cpp (0x485480) plays sequence 50, Construct, once on placement (state 0x35), and 0x486620 keeps the building busy while sequence 50 or 69 plays: a building goes up for as long as its _HC model's Construct run, 70 frames at 25 a second for most (2.8 s), 35 for windtraps (40 Ordos), 45 helipads, 40 most turrets, 25 gas, 50 pop-up, 60 AT MGT, 5 walls; we had 1 s for all. The computer's buildings now go up too (they appeared whole), and its power plan counts what is still going up. Our weld sparks stop while the disc's model plays (its own carries sounds and some particles); without the disc our scaffolding stays.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Buildings going up, the player's and the computer's, show the disc's construction model playing its Construct run, with its sounds and particles, for as long as that run is, as GAME.EXE does; our scaffolding and weld sparks remain only without the disc.
<!-- SECTION:FINAL_SUMMARY:END -->
