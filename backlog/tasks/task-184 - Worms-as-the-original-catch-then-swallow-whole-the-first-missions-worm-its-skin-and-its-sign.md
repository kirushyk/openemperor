---
id: TASK-184
title: >-
  Worms as the original: catch, then swallow whole; the first missions' worm;
  its skin and its sign
status: Done
assignee: []
created_date: '2026-11-24T16:48:00Z'
updated_date: '2026-11-24T17:10:00Z'
labels: []
dependencies: []
ordinal: 379000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Reported: a worm from below kills at once instead of holding its catch till its mouth comes up; the first missions' worm never comes for the enemy, who walks to the wrong place; the surface worm only chews; its insides show over its skin; the wormsign's flash sometimes fills the screen.

From GAME.EXE: ForceWormStrike and the worm manager's own strikes (0x46d420, 0x46cc50) call 0x46cf40, which puts every unit within Size x 16 of the point into state 0x2f (vtable +0x244, 0x55d2d0): stopped, frozen in its pose, sinking 0.3 a update (0x55f446). The BigWorm unit (unitBigWorm.cpp, 0x566f10) counts its updates and at the 100th (0x566fd0) removes all in the same square (vtable +0x240, state 0x2e, gone without a wreck). The small worm has no ExplosionType, so no worm comes up for it ('Vertical Worm: no explosion effect'). A surface worm eats as it moves (0x55cf80, category 0x14 in state 8): whatever is within (its Size + the unit's Size) x 16 dies whole, with 'Worm attack' to its player. The first missions (ATStart, HKStart, ORStart) send a side with SideAIMove to script point 6 and strike at its first unit once it is near; a script's order must not be taken over by the opponent's own strategy.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A unit a worm from below comes up under stops, cannot fire or be ordered, and sinks, and is gone without a wreck when the worm's mouth closes at its 100th update
- [x] #2 A surface worm swallows whole what it moves over, within its size and the unit's
- [x] #3 A side sent somewhere by a script's order goes there and is not rallied or sent to attack by the opponent's strategy, so the first missions' worm comes for it
- [x] #4 The surface worm's skin is drawn over its insides
- [x] #5 A wormsign never fills the screen
- [x] #6 Tests cover the catch, the swallow, and the scripted side's order
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Worms from below now catch (units stop, cannot fire or be fired on, ignore orders, sink 0.3 a update) and swallow at the rising worm's 100th update everything in its square, gone whole with no wreck (Wound::Eaten); the small worm's catch goes as long after. A moving surface worm swallows whole what it goes over within (3 + the unit's size) x 16, but for owners repelling worms. A script's ordered side is kept out of the opponent strategy's rallying and attacks, so ATStart/HKStart/ORStart's side reaches script point 6 and the worm strikes. See-through model parts are also drawn into the depth only before the solid models (a new screens list, Metal), so the worm's skin hides its jaw. Model parts with corners beyond 10000 units (two junk bolts in each of WormSign0-2) are left without faces, which ends the full-screen flash. Not checked on screen: the skin and the first missions' worm.
<!-- SECTION:FINAL_SUMMARY:END -->
