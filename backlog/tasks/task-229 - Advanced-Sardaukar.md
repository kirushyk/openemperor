---
id: TASK-229
title: Advanced Sardaukar
status: Done
assignee: []
created_date: '2026-11-29T18:30:00Z'
updated_date: '2026-11-29T19:28:00Z'
labels: []
dependencies: []
ordinal: 425000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
IMADVSardaukar from Rules.txt and GAME.EXE: upgraded Sardaukar barracks, gun and knife
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The upgraded Sardaukar barracks makes it
- [x] #2 It uses its gun, and its knife on infantry within MaxRange, as GAME.EXE has it
- [x] #3 Tests cover it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Role::ImAdvSardaukar (IMADVSardaukar) replaces the extra: upgraded Sardaukar barracks, 1800 health, BPV, speed 7, view 12, 350, 18 s (689 against 432), its levels (damage 50, armour 50, self-repair). IMADVSardaukarGun fires InfLaser_B (300, Laser_W, 50, 10 tiles, AntiAircraft, IsLaser); draw_knives switches to IMADVSardaukarKnife's Stab_B (1000, Stab_W, 34, 1 tile) on enemy infantry within its MaxRange 5 and goes up to him, as GAME.EXE's class 0x12 (vtable 0x5cac14, slot 0xf4 at 0x5664b0) has it. Laser on a shield that is up: both destroyed (0x563bf8). Tests: two laser tanks, laser tank and elite Sardaukar both ways, broken shield, knife.
<!-- SECTION:FINAL_SUMMARY:END -->
