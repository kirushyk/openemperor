---
id: TASK-211
title: Hawk Strike for the Atreides
status: Done
assignee: []
created_date: '2026-11-27T03:04:00Z'
updated_date: '2026-11-27T04:49:00Z'
labels: []
dependencies: []
ordinal: 406000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The Atreides palace's ATHawkWeapon: charge from BuildTime 4536; the palace opens (Move Start) and plays ATPalaceBeam; Hawk_B (Speed 16, BlastRadius 128, 1000 HEAT, enemies only) reaches the target, where athawkstrike.XBF plays with its sounds (Image, Screech, Wingbeat). Each enemy unit with a HawkEffect in its radius is marked with HawkHit.xbf for HawkStrikeDuration (500 updates): its owner cannot command it, and it flees by land to the nearest map edge, which it may cross to leave the battle. Speech: ATSpecWepStart/Ready, IncomingHawk/ORIncomingHawk.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Recharge takes BuildTime 4536 updates
- [x] #2 The palace beam and the hawk strike play from the disc's models with their sounds
- [x] #3 Struck enemy units show the hawk mark, take Hawk_B's damage, cannot be commanded and flee to the nearest edge, leaving the map if they reach it, for HawkStrikeDuration
- [x] #4 Preparing, ready and incoming lines are said as UI_Comp.txt gives them
- [x] #5 Tests cover the strike and the fleeing
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Hawk Strike charges for 4536/25 s; the AT palace opens (Move Start, 69 frames), plays ATPalaceBeam, Hawk_B goes at Speed 16 and lands: 1000 HEAT within 128 to enemies, up to aircraft; athawkstrike.XBF plays with its Image/Screech/Wingbeat sounds. Struck enemy units (not buildings or towers) get Unit::fleeing for HawkStrikeDuration (20 s): unselectable, can attack nothing, destination forced to the nearest edge each update; units::fled_off_the_map removes them within a tile of the edge. HawkHit.xbf drawn over them. Speech G048/G054 and IncomingHawk G060 / ORIncomingHawk G062. Tests in weapons, units, game.
<!-- SECTION:FINAL_SUMMARY:END -->
