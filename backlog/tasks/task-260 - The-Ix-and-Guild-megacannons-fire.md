---
id: TASK-260
title: The Ix and Guild megacannons fire
status: Done
assignee: []
created_date: '2026-12-02T06:07:00Z'
updated_date: '2026-12-02T06:14:00Z'
labels: []
dependencies: []
ordinal: 456000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
IXMegaCannon and GUMegaCannon were unarmed towers. Their rules' turrets fire IXPlasma_B / GUPlasma_B: lobbed (Trajectory), 3000 damage, Flame_W, BlastRadius 160 at full strength (ReduceDamageWithDistance = False), 50% to friends, ReloadCount 100, MaxRange 255 tiles.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each megacannon fires its plasma at enemies on the ground, lobbed, with the rules' damage, warhead, blast and reload
- [x] #2 Its gun raises as far as its rules' TurretXRotation allows: the Ix one 10 to 90 degrees, the Guild one 50 to 90
- [x] #3 It goes for what is within its ViewRange of 10 tiles, as our towers do not share their side's sight, rather than the shell's 255
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
WeaponKind::MegaPlasma for IXMegaCannon and GUMegaCannon, from their rules' turrets: IXPlasma_B/GUPlasma_B, 3000 damage, Flame warhead, burst 160 even (ReduceDamageWithDistance = False), 50% to friends, reload 100 updates (4 s), ground only, lobbed with the shell sped for its MaxRange of 255 tiles and the gun raising 10-90 degrees (Ix) or 50-90 (Guild) as TurretXRotation has it. Lobbed so, a near target is shelled nearly straight up and hit some 7 s later. It goes for what is within its ViewRange of 10 tiles (our choice: our towers do not share their side's sight; 255 would reach the whole map). Shells and flashes use the disc's plasma models, already in the gun looks. Not done: DisableWithLowPower, UnstealthRange.
<!-- SECTION:FINAL_SUMMARY:END -->
