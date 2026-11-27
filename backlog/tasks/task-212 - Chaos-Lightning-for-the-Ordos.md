---
id: TASK-212
title: Chaos Lightning for the Ordos
status: Done
assignee: []
created_date: '2026-11-27T03:04:00Z'
updated_date: '2026-11-27T04:49:00Z'
labels: []
dependencies: []
ordinal: 407000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The Ordos palace's ORBeamWeapon: charge from BuildTime 6220; the palace opens and plays ORPalaceLightning with the ChaosLightning sound; Beserk_B (Speed 32, BlastRadius 128, 1000 HEAT, enemies only) reaches the target, where OrdosLightning.XBF plays. Each enemy unit or tower with a ChaosEffect in its radius is marked with SFX_Chaos_0/1/2 (Large/Medium/Small) for LightningDuration (300 updates), cannot be commanded by its owner, and attacks its own side's units and buildings nearby. Speech: ORSpecWepStart/Ready, ATIncomingChaos/IncomingChaos.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Recharge takes BuildTime 6220 updates
- [x] #2 The palace lightning and the strike play from the disc's models with the ChaosLightning sound
- [x] #3 Struck enemies show the chaos mark of their size, take Beserk_B's damage, cannot be commanded and attack their own side nearby for LightningDuration
- [x] #4 Preparing, ready and incoming lines are said as UI_Comp.txt gives them
- [x] #5 Tests cover the strike and the turning on friends
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Chaos Lightning charges for 6220/25 s; the OR palace opens (147 frames), plays ORPalaceLightning with the ORBeamWeapon sound (ChaosLightning), Beserk_B goes at Speed 32 and lands like Hawk_B; OrdosLightning.XBF plays. Struck enemy units and towers get Unit::berserk for LightningDuration (12 s): unselectable, attack no enemy, and are given a Forced target on the nearest unit or building of their own side within sight (towers: range), so their shots hurt friends fully. SFX_Chaos_2/1/0 drawn by size. Speech G052/G058 and ATIncomingChaos G064 / IncomingChaos G066. Tests in weapons, units, game.
<!-- SECTION:FINAL_SUMMARY:END -->
