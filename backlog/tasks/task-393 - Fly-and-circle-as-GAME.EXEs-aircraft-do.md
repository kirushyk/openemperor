---
id: TASK-393
title: Fly and circle as GAME.EXE's aircraft do
status: In Progress
assignee: []
created_date: '2026-12-28T11:14:00Z'
updated_date: '2026-12-28T11:32:00Z'
labels: []
dependencies: []
ordinal: 591000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Aircraft circle at full speed, join the circle from outside and turn aside from each other. GAME.EXE's (docs/game-exe.md, How aircraft fly and circle) fly straight to a point as their nose comes round, circle at a quarter of their speed after passing over it, and make room by climbing or going off. Written from the code read again: what it gains of speed is used for nothing, and going off at random is how idle ones make room.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 What circles passes over its point, then circles it at a quarter of its Speed, turning as 0x041ce0 does
- [ ] #2 Of two about to touch one rises over the other, and neither turns aside
- [ ] #3 Tests cover it, all missions run as before and battles stay in step
- [ ] #4 One with nothing to do goes off some way when another comes upon it, as 0x0434aa has it
- [ ] #5 They lean as 0x041810 has it
- [ ] #6 What flies turns on its way and goes straight there as 0x042030 does
<!-- AC:END -->
