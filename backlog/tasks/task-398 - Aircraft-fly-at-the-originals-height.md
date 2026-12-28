---
id: TASK-398
title: Aircraft fly at the original's height
status: Done
assignee: []
created_date: '2026-12-28T15:55:00Z'
updated_date: '2026-12-28T21:23:00Z'
labels: []
dependencies: []
ordinal: 596000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
GAME.EXE keeps what flies at 450 (0x5c4e44, 0x441fb0), over the map's level whatever the ground is; ours at CRUISE_ALTITUDE 181 over the ground below. Check what hangs on it: ranges, landing, carryalls' cables, the camera, the shadows.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Aircraft fly, climb and come down between the heights GAME.EXE's do
- [x] #2 Landing, carrying and shooting at aircraft still work at that height
- [x] #3 Carryalls come down on what they take and leave, with no winch or cables, as GAME.EXE's do
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
What flies keeps at 450 over the map's level and climbs, lands, jumps and parachutes as GAME.EXE has it. Carryalls come down on what they take, hold it 8 updates and carry it right under them; the winch and cables are gone. Saves are version 13. Missions: 50, 51 and 50 won with both opponents, as before; the two-player test stays in step over 155 battles. Not yet seen on screen: a carryall picking up.
<!-- SECTION:FINAL_SUMMARY:END -->
