---
id: TASK-261
title: The models' particle systems as GAME.EXE runs them
status: Done
assignee: []
created_date: '2026-12-03T00:08:00Z'
updated_date: '2026-12-03T00:33:00Z'
labels: []
dependencies: []
ordinal: 457000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
GAME.EXE's particle manager (library read at 0x4b3880/0x4b34c0, emitters started and stopped by animation events 3 and 4 through 0x46e170, spawned and moved once an update at 0x4b2190 and 0x4b2ca0) gives off the flame of the flame infantry and the flame tank, the chemical trooper's gas, the carryalls' engine smoke and downwash, the flash when infantry are run over or blown up, and the buildings' flashing lights. Read each model's particle systems and its exact event table, run them in the simulation, and draw them with their pictures, colours and blending; the buildings' flashes not cut by the ground or walls they sit on.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each model's particle systems and the frames its animation starts and stops them on are read as GAME.EXE reads them
- [x] #2 Flame infantry run over or blown up give off the particle systems their death runs start
- [x] #3 Carryalls give off their models' particle systems as they fly, hover, land and take off, in place of our own jets and vapour
- [x] #4 Flame infantry, flame tanks and chemical troopers fire with their models' particle systems in place of our cones
- [x] #5 Buildings' lights and flashes show with their systems' pictures, colours and blending, not cut by the ground or walls under them
- [x] #6 Tests cover it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Each model's particle systems and the exact table of what its animation sets off are read as GAME.EXE reads them (xbf::particles, 0x4b3880/0x4b34c0/0x5447c0). The battle keeps each unit's and dead soldier's systems going from the frames its animation passes (events 3 and 4), gives off and moves their particles once an update as 0x4b2190/0x4b2ca0 do, at most 2000; the renderer draws each with its system's pictures, color (the decal shader now tints by vertex color) and blending (added unless '@'), brought towards the camera by half its width so walls and ground do not cut it. Flame infantry, flame tanks and chemical troopers fire with their systems instead of our cones, their run of firing playing again each reload; carryalls give off their engines' and downwash's instead of our jets and vapour; deaths give off the flash and smoke their runs start; buildings' lights and flashes come from their systems instead of our glints, as do the factory's, refinery's and beacon's smoke. Docs: game-exe.md has the format and the update; TASK-262 follows up the one-frame-late guess for sounds and pictures.
<!-- SECTION:FINAL_SUMMARY:END -->
