---
id: TASK-227
title: Atreides sonic tank
status: Done
assignee: []
created_date: '2026-11-29T18:30:00Z'
updated_date: '2026-11-29T19:21:00Z'
labels: []
dependencies: []
ordinal: 423000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
ATSonicTank from Rules.txt and GAME.EXE: Atreides factory with a starport, its sonic wave hurting all it passes through
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The Atreides factory makes the sonic tank with its rules' figures, needing a starport
- [x] #2 Its sonic wave hurts everything along its path as GAME.EXE has it
- [x] #3 Tests cover it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Role::AtSonicTank replaces the extra: Atreides factory with a starport, 2000 health, Medium, speed 4, turn 0.1, crushes, 1400, 45 s, its levels. WeaponKind::Sonic: Sound_B (900, Sound_W, ReloadCount 45, Speed 20, MaxRange 10, FriendlyDamageAmount 50) flies straight to its range and hurts each unit it passes once (pass_through), friends by half; drawn with the disc's lsonic and sonicflash, a pale ripple without the disc. The Fedaykin fires SoundInf_B (238, 40, 5 tiles) with it.
<!-- SECTION:FINAL_SUMMARY:END -->
