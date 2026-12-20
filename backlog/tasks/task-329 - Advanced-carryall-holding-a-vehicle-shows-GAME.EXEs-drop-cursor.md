---
id: TASK-329
title: Advanced carryall holding a vehicle shows GAME.EXE's drop cursor
status: Done
assignee: []
created_date: '2026-12-20T12:05:00Z'
updated_date: '2026-12-20T12:11:00Z'
labels: []
dependencies: []
ordinal: 527000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
User: with a vehicle in hand, the advanced carryall's cursor over where it would put it down should be the original's (a circle with arrows out), not the pick-up claw. Check GAME.EXE's cursor choice (0x4b9cd0 returns an action, mapped to a cursor at its caller 0x4bb9d3).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The cursor where a loaded carryall would drop is the one GAME.EXE shows
- [x] #2 A test covers it
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
GAME.EXE: the cursor chooser 0x4b9cd0 returns an action, stored at +0x198 by 0x4bb9d3 and turned into a cursor by 0x4bd0d0's table at 0x4bd2b4 (cursor ids by the name table at 0x5f46d0: 14 DEPLOY, 16 PICKUP, 25 CANT_DEPLOY). Over the ground it returns action 21 (DEPLOY) when every selected unit of the player's can deploy there (0x4ba26b loop, vtable +0xf0 and +0x98 == 0, 0x4ba2d8); for a carryall with a load, deploying is putting it down. Action 32 (PICKUP) is for a vehicle to lift (0x4ba162).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A loaded advanced carryall now shows the original's deploy cursor (CU_Deploy) where it would put its vehicle down, instead of the pick-up claw, and only when all that is selected could, as GAME.EXE has it. The carryall cursor test checks it.
<!-- SECTION:FINAL_SUMMARY:END -->
