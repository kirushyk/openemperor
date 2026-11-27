---
id: TASK-210
title: Death Hand as the original
status: Done
assignee: []
created_date: '2026-11-27T03:04:00Z'
updated_date: '2026-11-27T04:49:00Z'
labels: []
dependencies: []
ordinal: 405000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The Harkonnen palace's Death Hand as the original's rules and disc have it: charge from HKDeathHand's BuildTime (5184 updates); the palace raises its warhead (Move Start) and the HK_Deathhand_H0 missile leaves from its WarHead# point, flying at Speed 40 with its DeathHandLaunch sound; DeathHandBomb (5000, Death_W, BlastRadius 96, no fall-off) with DHBigExplosion's model and sound; the DeathHandSplat left behind (10 tiles, Lifespan 1000, fade 100, deathhandhit2.tga) firing DeathHandSplat_B (15, DeathHandSplat_W, radius 320, friend and foe) each update. Speech: HKSpecWepStart/Ready and the incoming lines.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Recharge takes BuildTime 5184 updates at 25 a second, starting when the palace is finished
- [x] #2 The disc's missile model flies from the palace's warhead to the target, with its launch sound
- [x] #3 The blast does DeathHandBomb's damage by Death_W and plays DHBigExplosion with its sound
- [x] #4 The radiation stain is DeathHandSplat: 10 tiles of deathhandhit2.tga, 40 s, fading over the last 4 s, hurting everyone in 320 by DeathHandSplat_W each update
- [x] #5 Preparing, ready and incoming lines are said as UI_Comp.txt gives them
- [x] #6 Tests cover the flight, blast and stain
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Death Hand charges for BuildTime 5184/25 s from the finished palace and after each launch; the HK palace plays Move Start, then HK_Deathhand_H0 leaves from its model's HK_warhead (end of Move Start) and arcs to the target at Speed 40 with its Move run's DeathHandLaunch. DeathHandBomb (5000, Death_W, 96, even, sparing its side) in DHBigExplosion with its LargeBuildingBang; then the DeathHandSplat stain (deathhandhit2.tga, 10 tiles, 1000 updates, fading over 100) setting off DeathHandSplat_B (15, DeathHandSplat_W, 320, friend and foe) each update. Deployed Devastators use the same bomb without the splat. The invented falling missile, mushroom, particle explosion and green poison are gone. Speech UI-G050/G056 and the incoming G068/G070/G072. Tests in weapons and game.
<!-- SECTION:FINAL_SUMMARY:END -->
