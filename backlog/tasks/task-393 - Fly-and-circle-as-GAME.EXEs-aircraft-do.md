---
id: TASK-393
title: Fly and circle as GAME.EXE's aircraft do
status: In Progress
assignee: []
created_date: '2026-12-28T11:14:00Z'
updated_date: '2026-12-28T11:14:00Z'
labels: []
dependencies: []
ordinal: 591000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Aircraft circle at full speed, join the circle from outside, are at full speed at once and turn aside from each other. GAME.EXE's (docs/game-exe.md, How aircraft fly and circle) circle at a quarter of their speed after passing over the point, gain 0.4 of speed an update, turn at up to twice TurnRate on the way, and climb over each other.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 What circles passes over its point, then circles it at a quarter of its Speed, turning as 0x041ce0 does
- [ ] #2 What flies gains speed and turns on its way as 0x042030 does
- [ ] #3 Of two about to touch one rises over the other, and neither turns aside
- [ ] #4 One whose errand came to nothing wanders as 0x0434aa has it
- [ ] #5 Tests cover it, all missions run as before and battles stay in step
<!-- AC:END -->
