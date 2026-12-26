---
id: TASK-349
title: Drawing a gunship keeps the frame rate
status: In Progress
assignee: []
created_date: '2026-12-22T19:36:00Z'
updated_date: '2026-12-22T20:43:00Z'
labels: []
dependencies: []
ordinal: 547000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Rendering the Harkonnen gunship drops the frame rate.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 It is as GAME.EXE does it, by its rules, data and disassembly
- [ ] #2 Tests cover it
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Not reproduced headless. Measured with the disc's models: drawing one gunship 6.6 µs against 7.9 µs for an Atreides ornithopter and an assault tank; a whole frame of a battle with 12 gunships firing at targets 1.20-1.26 ms, the same as with 12 ornithopters (1.24 ms), fewer vertices (65k vs 83k), similar particles (174 vs 280 motes). The simulation with their model particles is 41 µs per update for either. So it is not the CPU side of drawing or simulating. Still to check: the GPU (overdraw of the model's @!sand particles, 20 a burst at takeoff), sounds, or a specific situation. Needs from the user: when it drops (flying, firing, landing, many of them?) and which mission.
<!-- SECTION:NOTES:END -->
