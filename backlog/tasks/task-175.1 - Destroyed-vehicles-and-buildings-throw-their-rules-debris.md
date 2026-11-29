---
id: TASK-175.1
title: Destroyed vehicles and buildings throw their rules' debris
status: Done
assignee: []
created_date: '2026-11-29T00:57:00Z'
updated_date: '2026-11-29T01:05:00Z'
labels: []
dependencies: []
parent_task_id: TASK-175
ordinal: 416000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The disc's debris*.xaf name the models (debris\debris.xbf, debris1, debris2) of the rules' [DebrisTypes] (ArtIni: DebrisLarge Xaf debris.xaf, DebrisMedium debris1.xaf, DebrisSmall debris2.xaf). When a unit's or building's health reaches 0 the original (GAME.EXE 0x4857d1, 0x55ebdc) throws 10 pieces of its rules' Debris (0x4a15a0): each at speed 12-50 a tick, tilted up to 50 degrees from straight up, at a random heading, living 10-29 updates, spinning 2-9 degrees a tick about x and about y with random signs. Each update (0x4a1060): 2 of gravity, 7% drag, a bounce off the ground keeping 10% of the speed, gone once the bounce is under 0.5 or off the map; the spins slow by 0.9996 and 0.9997.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Destroyed kinds whose rules have Debris throw 10 pieces of its model, as the original throws and moves them
- [x] #2 Kinds without Debris in the rules throw none
- [x] #3 Tests cover the throw, the flight and the disc's models
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Destroyed vehicles, aircraft, buildings and towers throw 10 pieces of their rules' Debris (161 kinds of ours have one; the rest throw none), drawn with the disc's debris\debris*.xbf that the art list's debris*.xaf name. Thrown and moved as GAME.EXE's debris.cpp: 12-50 a tick, up to 50 degrees from up at any heading, 10-29 updates, spins of 2-9 degrees a tick about x and up slowing by 0.9996 and 0.9997; each update 2 of gravity, 7% drag, bouncing with a tenth of the speed, gone once a bounce is under 0.5 or off the map. Not done (docs/not-implemented.md): MissileTrail smoke, the '%' parts thrown off, a bullet's Debris.
<!-- SECTION:FINAL_SUMMARY:END -->
