---
id: TASK-242
title: Show the leech on the vehicle it feeds on
status: Done
assignee: []
created_date: '2026-12-01T03:01:00Z'
updated_date: '2026-12-01T03:02:00Z'
labels: []
dependencies: []
ordinal: 438000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Each vehicle model on the disc has a ?~~2{LEECH} part (14-18 faces of the see-through Leeched_128.tga) that GAME.EXE finds by name (0x4fab68) and shows while the vehicle is leeched. Also checked: GAME.EXE gives the leech its bullet's Health 200 and ShieldHealth 2 (0x4c2389) and takes damage from the vehicle's own side off that life, after armour, before hurting the vehicle (0x563b5e); a dead leech frees the vehicle.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A leeched vehicle shows its model's leech part, an unleeched one does not
- [x] #2 Friendly fire frees the vehicle as GAME.EXE has it
- [x] #3 A test covers the leech part
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Part.leech marks a model's {LEECH} part; gather gives it its see-through faces and draw_posed shows it only when Posed.leeched, set from unit.leech. Friendly fire already matched GAME.EXE (own side's damage after armour wears the leech's 200; the vehicle is hurt too), so it is unchanged: a shot doing 200 or more after armour frees the vehicle at once.
<!-- SECTION:FINAL_SUMMARY:END -->
