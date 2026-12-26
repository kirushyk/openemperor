---
id: TASK-352
title: The sonic tank's air targets are as the rules have them
status: Done
assignee: []
created_date: '2026-12-22T19:36:00Z'
updated_date: '2026-12-22T19:39:00Z'
labels: []
dependencies: []
ordinal: 550000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The sonic weapon cannot attack air targets: check DevRocket-like AntiAircraft for Sonic_B and match.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 It is as GAME.EXE does it, by its rules, data and disassembly
- [x] #2 Tests cover it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
WeaponKind::can_target now follows the rules' AntiAircraft: the sonic tank's Sound_B, the deviator's Deviate_B, the leech's Leech_B and the pop-up turret's PopUp_B reach only the ground; the rest of what was let aim up (HEAT_B, Rocket_B, Gunship_B, HKADP_B, HKGunTurret_B, TrailMissile_B) are marked so. Test: only_what_the_rules_mark_anti_aircraft_reaches_the_air.
<!-- SECTION:FINAL_SUMMARY:END -->
