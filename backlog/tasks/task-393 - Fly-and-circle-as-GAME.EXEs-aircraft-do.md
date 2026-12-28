---
id: TASK-393
title: Fly and circle as GAME.EXE's aircraft do
status: Done
assignee: []
created_date: '2026-12-28T11:14:00Z'
updated_date: '2026-12-28T12:57:00Z'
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
- [x] #1 What circles passes over its point, then circles it at a quarter of its Speed, turning as 0x041ce0 does
- [x] #2 Of two about to touch one rises over the other, and neither turns aside
- [x] #3 Tests cover it, all missions run as before and battles stay in step
- [x] #4 One with nothing to do goes off some way when another comes upon it, as 0x0434aa has it
- [x] #5 They lean as 0x041810 has it
- [x] #6 What flies turns on its way and goes straight there as 0x042030 does
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Aircraft fly, turn, circle, lean, rise over each other and make room as GAME.EXE's do (src/units.rs). 1208 tests pass; missions won 50/51/49 with both opponents, as before; the two-player test stays in step over 156 missions. Not looked at on screen: the Mac was locked. Still other than the original: the flying height, and the gunship's and ornithopter's own ways to attack.
<!-- SECTION:FINAL_SUMMARY:END -->
