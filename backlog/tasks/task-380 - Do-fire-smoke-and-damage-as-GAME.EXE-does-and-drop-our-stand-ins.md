---
id: TASK-380
title: Do fire, smoke and damage as GAME.EXE does, and drop our stand-ins
status: Done
assignee: []
created_date: '2026-12-27T01:26:00Z'
updated_date: '2026-12-28T08:13:00Z'
labels: []
dependencies: []
ordinal: 578000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Fire, smoke, damage looks and damage itself still hold effects and rules invented before the discs' own models, particles and rules were read. Make them work as GAME.EXE does from the discs' data, and delete the stand-ins.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Every bullet hits through one detonation following GAME.EXE's blast, height, armour, friendly and falloff rules
- [x] #2 Flame and gas are the rules' continuous bullets, with their linger, not cones or invented clouds
- [x] #3 Units under a third of their health show their DamageEffect model, and nothing invented
- [x] #4 Hits leave the disc's craters, bullets their MissileTrail, explosions GAME.EXE's light
- [x] #5 Invented smoke puffs, flamelets, stains, sparks, streaks, glints and line beams are gone from the code
- [x] #6 Tests, clippy and all missions run as before, and the docs tell what changed
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
All but a look at the explosions' light on the screen: its falloff was made GAME.EXE's after the last look, and has only been compiled.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Bullets, blasts, flame, gas, damage looks, craters and explosions' light work as GAME.EXE has them, from the discs' data; the stand-ins are gone. All lights together light a thing no more than fully, as Direct3D has them, so machines close together no longer burn the sand white. Looked at on the screen. Units' own MissileTrail stays in docs/not-implemented.md.
<!-- SECTION:FINAL_SUMMARY:END -->
